//! WireGuard profile management. Connecting and disconnecting go through the
//! privileged helper and always require the user's explicit action.

use std::path::{Path, PathBuf};

use wraith_core::privileged::{PrivilegedAction, WgStatus};
use wraith_core::validate::InterfaceName;
use wraith_database::vpn::{NewVpnProfile, VpnProfile};
use wraith_network::interfaces::{NetInterface, list_interfaces};
use wraith_network::{ping::run_ping, routes};
use wraith_vpn::{WgConfigSummary, import_profile, parse_wg_config};

use crate::errors::{AppError, AppResult};
use crate::models::{
    ConnectPreview, ConnectResult, ImportVpnRequest, VpnProfileView, VpnRuntime, VpnVerification,
};
use crate::services::diagnostics;
use crate::services::system::INTERNET_PROBE;
use crate::state::AppState;

/// Parse a profile's config file into a secret-free summary.
pub fn load_summary(path: &Path) -> Result<WgConfigSummary, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    Ok(parse_wg_config(&text))
}

fn runtime(interfaces: &[NetInterface], iface: &str, internet_dev: Option<&str>) -> VpnRuntime {
    let found = interfaces.iter().find(|i| i.name == iface);
    VpnRuntime {
        interface_exists: found.is_some(),
        up: found.is_some_and(NetInterface::is_active),
        addresses: found.map(|i| i.addresses.clone()).unwrap_or_default(),
        carries_internet: internet_dev == Some(iface),
    }
}

async fn interfaces_and_internet(
    state: &AppState,
) -> AppResult<(Vec<NetInterface>, Option<String>)> {
    state
        .blocking(|r| {
            let ifs = list_interfaces(r)?;
            let dev = routes::route_get(r, INTERNET_PROBE)
                .ok()
                .and_then(|x| x.device);
            Ok((ifs, dev))
        })
        .await
}

/// All profiles with parsed summaries and live status.
pub async fn list(state: &AppState) -> AppResult<Vec<VpnProfileView>> {
    let profiles = state.db.list_vpn_profiles().await?;
    let (ifs, internet) = interfaces_and_internet(state).await?;
    Ok(profiles
        .into_iter()
        .map(|p| {
            let (summary, config_error) = match load_summary(Path::new(&p.config_path)) {
                Ok(s) => (Some(s), None),
                Err(e) => (None, Some(e)),
            };
            let runtime = runtime(&ifs, &p.interface_name, internet.as_deref());
            VpnProfileView {
                profile: p,
                summary,
                config_error,
                runtime,
            }
        })
        .collect())
}

/// Import a configuration file chosen by the user.
pub async fn import(state: &AppState, req: ImportVpnRequest) -> AppResult<VpnProfileView> {
    let iface = InterfaceName::parse(req.interface_name.trim())?;
    let source = PathBuf::from(req.source_path.trim());
    if !source.is_absolute() {
        return Err(AppError::Invalid(
            "choose the configuration file with the file picker (absolute path required)".into(),
        ));
    }
    let (ifs, _) = interfaces_and_internet(state).await?;
    if ifs.iter().any(|i| i.name == iface.as_str()) {
        return Err(AppError::Conflict(format!(
            "a network interface named {iface} already exists on this system; choose another name"
        )));
    }
    let profiles_dir = state.paths.profiles_dir();
    let iface2 = iface.clone();
    let imported =
        tokio::task::spawn_blocking(move || import_profile(&source, &profiles_dir, &iface2))
            .await??;
    let path_str = imported.config_path.to_string_lossy().into_owned();
    let inserted = state
        .db
        .insert_vpn_profile(&NewVpnProfile {
            name: req.name.trim(),
            provider: req
                .provider
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty()),
            endpoint: imported.summary.primary_endpoint(),
            interface_name: iface.as_str(),
            config_path: &path_str,
            expected_country: req
                .expected_country
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty()),
            notes: req
                .notes
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty()),
        })
        .await;
    let profile = match inserted {
        Ok(p) => p,
        Err(e) => {
            // Remove only the copy we just created.
            let _ = std::fs::remove_file(&imported.config_path);
            return Err(e.into());
        }
    };
    let rt = runtime(&ifs, &profile.interface_name, None);
    Ok(VpnProfileView {
        profile,
        summary: Some(imported.summary),
        config_error: None,
        runtime: rt,
    })
}

/// Delete a profile. Refused while its interface exists.
pub async fn delete(state: &AppState, id: i64, delete_file: bool) -> AppResult<()> {
    let p = state.db.vpn_profile(id).await?;
    let (ifs, _) = interfaces_and_internet(state).await?;
    if ifs.iter().any(|i| i.name == p.interface_name) {
        return Err(AppError::Conflict(
            "disconnect the profile before deleting it".into(),
        ));
    }
    state.db.delete_vpn_profile(id).await?;
    if delete_file {
        let path = PathBuf::from(&p.config_path);
        if path.parent() == Some(state.paths.profiles_dir().as_path()) {
            let _ = std::fs::remove_file(path);
        }
    }
    Ok(())
}

/// What connecting would change, and anything that blocks it.
pub async fn preview(state: &AppState, id: i64) -> AppResult<ConnectPreview> {
    let p = state.db.vpn_profile(id).await?;
    let (ifs, internet) = interfaces_and_internet(state).await?;
    let mut blockers = Vec::new();
    let mut warnings = Vec::new();
    let summary = match load_summary(Path::new(&p.config_path)) {
        Ok(s) => {
            blockers.extend(s.privileged_use_errors());
            s
        }
        Err(e) => {
            blockers.push(e);
            WgConfigSummary::default()
        }
    };
    if ifs.iter().any(|i| i.name == p.interface_name) {
        blockers.push(format!(
            "interface {} already exists (already connected?)",
            p.interface_name
        ));
    }
    if let Some(dev) = internet.as_deref()
        && ifs.iter().any(|i| {
            i.name == dev && i.kind == wraith_network::interfaces::InterfaceKind::WireGuard
        })
    {
        warnings.push(format!("internet traffic currently goes through WireGuard interface {dev}; two full tunnels can conflict"));
    }
    if !summary.changes_default_route() {
        warnings.push("this profile is not a full tunnel (AllowedIPs does not include 0.0.0.0/0); Steam traffic may bypass it".into());
    }
    if summary.changes_dns() && !state.runner.has_tool(wraith_core::exec::Tool::Resolvconf) {
        blockers.push("the profile sets DNS= but `resolvconf` is not installed (pacman -S openresolv), so wg-quick would fail".into());
    }
    if !summary.warnings.is_empty() {
        warnings.extend(summary.warnings.iter().cloned());
    }
    let helper = state.refresh_helper().await;
    if let Some(problem) = helper.problem.clone() {
        blockers.push(problem);
    }
    Ok(ConnectPreview {
        profile_id: id,
        interface: p.interface_name.clone(),
        endpoint: summary.primary_endpoint().map(str::to_owned),
        changes_default_route: summary.changes_default_route(),
        changes_dns: summary.changes_dns(),
        dns_servers: summary.dns_servers.clone(),
        allowed_ips: summary
            .peers
            .iter()
            .flat_map(|p| p.allowed_ips.iter().map(ToString::to_string))
            .collect(),
        blockers,
        warnings,
        helper,
    })
}

/// Bring a profile up (explicitly approved by the user in the UI).
pub async fn connect(state: &AppState, id: i64) -> AppResult<ConnectResult> {
    let preview = preview(state, id).await?;
    if !preview.blockers.is_empty() {
        return Err(AppError::Conflict(preview.blockers.join("; ")));
    }
    let p = state.db.vpn_profile(id).await?;
    let interface = InterfaceName::parse(&p.interface_name)?;
    let data = state
        .privileged(PrivilegedAction::WgUp {
            config_path: PathBuf::from(&p.config_path),
            interface,
        })
        .await?;
    let log = data
        .get("log")
        .and_then(|l| l.as_str())
        .unwrap_or_default()
        .to_owned();
    let verification = verify(state, &p).await;
    if let Some(ip) = verification.public_ip.as_ref() {
        let _ = state
            .db
            .record_vpn_exit(id, &ip.info.ip.to_string(), ip.info.country_code.as_deref())
            .await;
    }
    Ok(ConnectResult { log, verification })
}

/// Post-connect verification: interface, routing, exit IP, connectivity.
pub async fn verify(state: &AppState, p: &VpnProfile) -> VpnVerification {
    let iface = p.interface_name.clone();
    let (ifs, internet) = interfaces_and_internet(state).await.unwrap_or_default();
    let interface_up = ifs.iter().any(|i| i.name == iface && i.is_active());
    let routed = internet.as_deref() == Some(iface.as_str());
    let (public_ip, public_ip_error) = match diagnostics::public_ip(state, true).await {
        Ok(r) => (Some(r), None),
        Err(e) => (None, Some(e.to_string())),
    };
    let exit_match = match (
        p.expected_country.as_deref(),
        public_ip
            .as_ref()
            .and_then(|r| r.info.country_code.as_deref()),
    ) {
        (Some(want), Some(got)) => Some(want.eq_ignore_ascii_case(got)),
        _ => None,
    };
    let connectivity = state
        .blocking(|r| Ok(run_ping(r, INTERNET_PROBE, 5, 200)?.stats))
        .await
        .ok();
    VpnVerification {
        interface_up,
        internet_interface: internet,
        routed_through_vpn: routed,
        public_ip,
        public_ip_error,
        exit_country_matches_expected: exit_match,
        connectivity,
    }
}

/// Bring a profile down.
pub async fn disconnect(state: &AppState, id: i64) -> AppResult<String> {
    let p = state.db.vpn_profile(id).await?;
    let interface = InterfaceName::parse(&p.interface_name)?;
    let data = state
        .privileged(PrivilegedAction::WgDown { interface })
        .await?;
    *state.public_ip.write().await = None;
    Ok(data
        .get("log")
        .and_then(|l| l.as_str())
        .unwrap_or_default()
        .to_owned())
}

/// Peer status (handshake, transfer) via the helper.
pub async fn peer_status(state: &AppState, id: i64) -> AppResult<WgStatus> {
    let p = state.db.vpn_profile(id).await?;
    let interface = InterfaceName::parse(&p.interface_name)?;
    let data = state
        .privileged(PrivilegedAction::WgStatus { interface })
        .await?;
    serde_json::from_value(data).map_err(|e| AppError::Internal(e.to_string()))
}
