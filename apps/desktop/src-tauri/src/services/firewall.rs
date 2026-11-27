//! Region filter / relay observation through the application-owned nftables
//! table. Preview and syntax validation run unprivileged; applying requires
//! the helper, an explicit approval and a matching preview hash.

use std::net::IpAddr;
use std::sync::Arc;

use chrono::Utc;
use sha2::{Digest, Sha256};
use wraith_core::exec::CommandRunner;
use wraith_core::privileged::{FirewallInspection, FirewallPlan, PrivilegedAction};
use wraith_firewall::{NamespacedNftChecker, parse_app_table, render_plan, validate_plan};

use crate::errors::{AppError, AppResult};
use crate::models::{
    FirewallApplyResult, FirewallInspectView, FirewallPreview, FirewallRequest, ObservedRelay,
    SyntaxCheck,
};
use crate::services::{sdr, system};
use crate::state::AppState;

fn sha(script: &str) -> String {
    hex::encode(Sha256::digest(script.as_bytes()))
}

/// Addresses that must never be blocked: DNS servers, gateway, VPN endpoints.
async fn protected(state: &AppState) -> Vec<IpAddr> {
    let mut out = Vec::new();
    if let Ok(st) = system::status(state).await {
        out.extend(st.dns.servers.iter().map(|s| s.address));
        out.extend(st.internet_gateway);
    }
    for p in state.db.list_vpn_profiles().await.unwrap_or_default() {
        if let Some(host) = p
            .endpoint
            .as_deref()
            .and_then(|e| wraith_core::validate::parse_endpoint(e).ok())
            && let wraith_core::validate::Target::Ip(ip) = host.0
        {
            out.push(ip);
        }
    }
    out.sort();
    out.dedup();
    out
}

fn normalize_codes(codes: &[String]) -> Vec<String> {
    let mut v: Vec<String> = codes
        .iter()
        .map(|c| c.trim().to_owned())
        .filter(|c| !c.is_empty())
        .collect();
    v.sort();
    v.dedup();
    v
}

/// Build plan + script, validate, and syntax-check in an isolated namespace.
pub async fn preview(state: &AppState, req: &FirewallRequest) -> AppResult<FirewallPreview> {
    let observe_pops = normalize_codes(&req.observe_pops);
    let block_pops = normalize_codes(&req.block_pops);
    let observe = sdr::relays_for(state, &observe_pops).await?;
    let block = sdr::relays_for(state, &block_pops).await?;
    let mut warnings = Vec::new();
    if !block_pops.is_empty() {
        warnings.push("Blocking relays only removes those data centers from what CS2 can reach. It does not choose a region for you and does not guarantee any matchmaking outcome.".into());
        let guard = state.sdr.read().await;
        if let Some(l) = guard.as_ref() {
            let total = l.config.pops.iter().filter(|p| p.has_relays()).count();
            if block_pops.len() >= total {
                warnings.push("Every POP with published relays would be blocked; CS2 online play would not work.".into());
            }
        }
    }
    let protected = protected(state).await;
    let plan = FirewallPlan {
        observe: observe.iter().map(|x| x.1).collect(),
        block: block.iter().map(|x| x.1).collect(),
    };
    let validated = validate_plan(&plan, &protected)?;
    let script = render_plan(&validated);
    let script_for_check = script.clone();
    let runner: Arc<dyn CommandRunner> = Arc::clone(&state.runner);
    let syntax_check = tokio::task::spawn_blocking(move || {
        let checker = NamespacedNftChecker::new(ArcRunner(runner));
        if !checker.available() {
            return SyntaxCheck {
                performed: false,
                ok: false,
                method: "unprivileged network namespace".into(),
                message: Some("unshare or nft is not installed".into()),
            };
        }
        match checker.check(&script_for_check) {
            Ok(()) => SyntaxCheck {
                performed: true,
                ok: true,
                method: "nft -c in an unprivileged network namespace".into(),
                message: None,
            },
            Err(e) => {
                let msg = e.to_string();
                // Kernels with user namespaces disabled cannot run the check.
                let performed =
                    !msg.contains("Operation not permitted") && !msg.contains("unshare failed");
                SyntaxCheck {
                    performed,
                    ok: false,
                    method: "nft -c in an unprivileged network namespace".into(),
                    message: Some(msg),
                }
            }
        }
    })
    .await?;
    let normalized = validated.to_plan();
    Ok(FirewallPreview {
        observe_count: normalized.observe.len(),
        block_count: normalized.block.len(),
        plan: normalized,
        script_sha256: sha(&script),
        script,
        observe_pops,
        block_pops,
        protected,
        syntax_check,
        dry_run: state.settings.read().await.firewall_dry_run,
        warnings,
    })
}

/// Apply a previewed plan. `approved_sha256` must equal the preview's hash,
/// guaranteeing that exactly what the user reviewed is applied.
pub async fn apply(
    state: &AppState,
    req: &FirewallRequest,
    approved_sha256: &str,
) -> AppResult<FirewallApplyResult> {
    let preview = preview(state, req).await?;
    if preview.script_sha256 != approved_sha256 {
        return Err(AppError::Conflict("the rules changed since you reviewed them (SDR data or settings changed); review the new preview".into()));
    }
    if preview.syntax_check.performed && !preview.syntax_check.ok {
        return Err(AppError::Invalid(format!(
            "nft rejected the ruleset: {}",
            preview.syntax_check.message.unwrap_or_default()
        )));
    }
    let plan_json =
        serde_json::to_string(&preview.plan).map_err(|e| AppError::Internal(e.to_string()))?;
    let action = if preview.plan.is_empty() {
        "remove"
    } else {
        "apply"
    };
    if preview.dry_run {
        let id = state
            .db
            .insert_firewall_change(
                action,
                &plan_json,
                None,
                &preview.script,
                "dry_run",
                Some("dry-run mode: nothing was changed"),
            )
            .await?;
        return Ok(FirewallApplyResult {
            dry_run: true,
            change_id: id,
            script: preview.script,
            message:
                "Dry-run mode is on: the ruleset was validated and recorded, nothing was changed."
                    .into(),
        });
    }
    run_privileged(
        state,
        action,
        PrivilegedAction::FirewallApply {
            plan: preview.plan.clone(),
        },
        &plan_json,
        &preview.script,
    )
    .await
}

async fn run_privileged(
    state: &AppState,
    action: &str,
    request: PrivilegedAction,
    plan_json: &str,
    script: &str,
) -> AppResult<FirewallApplyResult> {
    match state.privileged(request).await {
        Ok(data) => {
            let previous = data
                .get("previous")
                .filter(|v| !v.is_null())
                .map(ToString::to_string);
            let applied_script = data
                .get("script")
                .and_then(|s| s.as_str())
                .unwrap_or(script)
                .to_owned();
            let id = state
                .db
                .insert_firewall_change(
                    action,
                    plan_json,
                    previous.as_deref(),
                    &applied_script,
                    "applied",
                    None,
                )
                .await?;
            Ok(FirewallApplyResult {
                dry_run: false,
                change_id: id,
                script: applied_script,
                message: "Applied atomically to table inet wraithcs2.".into(),
            })
        }
        Err(e) => {
            let _ = state
                .db
                .insert_firewall_change(
                    action,
                    plan_json,
                    None,
                    script,
                    "failed",
                    Some(&e.to_string()),
                )
                .await;
            Err(e)
        }
    }
}

/// Remove the application table entirely.
pub async fn remove(state: &AppState) -> AppResult<FirewallApplyResult> {
    let script = wraith_firewall::render_removal();
    run_privileged(
        state,
        "remove",
        PrivilegedAction::FirewallRemove,
        "{\"observe\":[],\"block\":[]}",
        &script,
    )
    .await
}

/// Restore the state from before the most recent applied change.
pub async fn rollback(state: &AppState) -> AppResult<FirewallApplyResult> {
    let last = state
        .db
        .latest_applied_firewall_change()
        .await?
        .ok_or_else(|| AppError::NotFound("no applied firewall change to roll back".into()))?;
    let previous: FirewallPlan = match last.previous_plan_json.as_deref() {
        Some(json) => serde_json::from_str(json)
            .map_err(|e| AppError::Internal(format!("stored rollback state is unreadable: {e}")))?,
        None => FirewallPlan::default(),
    };
    let plan_json =
        serde_json::to_string(&previous).map_err(|e| AppError::Internal(e.to_string()))?;
    let script = render_plan(&validate_plan(&previous, &[])?);
    run_privileged(
        state,
        "rollback",
        PrivilegedAction::FirewallApply { plan: previous },
        &plan_json,
        &script,
    )
    .await
}

/// Read-only inspection (requires authentication because nft needs root).
pub async fn inspect(state: &AppState) -> AppResult<FirewallInspectView> {
    let data = state.privileged(PrivilegedAction::FirewallInspect).await?;
    let insp: FirewallInspection =
        serde_json::from_value(data).map_err(|e| AppError::Internal(e.to_string()))?;
    let app_table = match insp.app_table_json.as_deref() {
        Some(json) => parse_app_table(json)?,
        None => wraith_firewall::AppTableState::default(),
    };
    let guard = state.sdr.read().await;
    let index = guard
        .as_ref()
        .map(|l| l.config.relay_index())
        .unwrap_or_default();
    let mut relays: Vec<ObservedRelay> = app_table
        .observe
        .iter()
        .map(|e| ObservedRelay {
            address: e.address,
            pop_code: index.get(&e.address).map(|c| (*c).to_owned()),
            packets: e.packets,
            bytes: e.bytes,
            blocked: false,
        })
        .chain(app_table.block.iter().map(|e| ObservedRelay {
            address: e.address,
            pop_code: index.get(&e.address).map(|c| (*c).to_owned()),
            packets: e.packets,
            bytes: e.bytes,
            blocked: true,
        }))
        .collect();
    relays.sort_by_key(|r| std::cmp::Reverse(r.packets.unwrap_or(0)));
    Ok(FirewallInspectView {
        tables: insp.tables,
        app_table,
        relays,
        inspected_at: Utc::now(),
    })
}

/// Adapter so an `Arc<dyn CommandRunner>` can be moved into generic code.
struct ArcRunner(Arc<dyn CommandRunner>);

impl CommandRunner for ArcRunner {
    fn run(
        &self,
        spec: &wraith_core::exec::CommandSpec,
    ) -> wraith_core::CoreResult<wraith_core::exec::CommandOutput> {
        self.0.run(spec)
    }
    fn has_tool(&self, tool: wraith_core::exec::Tool) -> bool {
        self.0.has_tool(tool)
    }
}
