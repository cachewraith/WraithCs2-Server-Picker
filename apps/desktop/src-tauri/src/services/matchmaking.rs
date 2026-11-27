//! Matchmaking diagnostics workflow ("Russia Mode" and the other profiles).
//!
//! Read-only: it inspects and measures, and never changes VPN, routing, DNS or
//! firewall state. Each of the nine questions gets its own answer so that
//! public-IP country, relay location and game-server location are never
//! conflated.

use std::net::IpAddr;
use std::path::Path;

use chrono::Utc;
use tauri::{AppHandle, Emitter};
use wraith_network::dnsleak::{self, LeakVerdict};
use wraith_network::interfaces::list_interfaces;
use wraith_network::{dns, ping::run_ping, routes};

use crate::errors::{AppError, AppResult};
use crate::models::{
    DiagnosticStep, MatchmakingAnswers, MatchmakingReport, PingResponseLite, ProgressEvent,
    StepStatus,
};
use crate::services::system::INTERNET_PROBE;
use crate::services::verdict::{self, DISCLAIMER, VerdictInputs};
use crate::services::{diagnostics, vpn};
use crate::state::AppState;

struct Steps<'a> {
    app: &'a AppHandle,
    steps: Vec<DiagnosticStep>,
}

impl Steps<'_> {
    fn push(
        &mut self,
        id: &'static str,
        title: &'static str,
        status: StepStatus,
        detail: impl Into<String>,
    ) {
        let detail = detail.into();
        let _ = self.app.emit(
            "diagnostics:progress",
            ProgressEvent {
                run: "matchmaking",
                step: id,
                status,
                detail: detail.clone(),
            },
        );
        self.steps.push(DiagnosticStep {
            id,
            title,
            status,
            detail,
        });
    }

    fn running(&self, id: &'static str, detail: &str) {
        let _ = self.app.emit(
            "diagnostics:progress",
            ProgressEvent {
                run: "matchmaking",
                step: id,
                status: StepStatus::Info,
                detail: detail.into(),
            },
        );
    }
}

/// Run the workflow for a matchmaking profile.
pub async fn run(
    app: &AppHandle,
    state: &AppState,
    profile_id: i64,
) -> AppResult<MatchmakingReport> {
    let profile = state.db.region_profile(profile_id).await?;
    let is_vpn = matches!(profile.profile_type.as_str(), "russia_vpn" | "custom_vpn");
    let default_target = state.settings.read().await.target_country.clone();
    let target_country = match profile.profile_type.as_str() {
        "russia_vpn" => Some(profile.country_code.clone().unwrap_or_else(|| "RU".into())),
        "custom_vpn" => profile.country_code.clone(),
        "direct" | "diagnostic" => profile.country_code.clone().or(Some(default_target)),
        _ => None,
    };
    let mut s = Steps {
        app,
        steps: Vec::new(),
    };

    // 1. VPN profile exists.
    let vpn_profile = match profile.vpn_profile_id {
        Some(id) => state.db.vpn_profile(id).await.ok(),
        None => None,
    };
    if is_vpn {
        match &vpn_profile {
            Some(v) => s.push("vpn_profile", "VPN profile", StepStatus::Pass, format!("{} (interface {})", v.name, v.interface_name)),
            None => s.push("vpn_profile", "VPN profile", StepStatus::Fail, "No VPN profile is assigned. Import a WireGuard configuration and select it for this profile."),
        }
    } else {
        s.push(
            "vpn_profile",
            "VPN profile",
            StepStatus::Skip,
            "Not used by this profile.",
        );
    }

    // 2. Config valid.
    let summary = vpn_profile
        .as_ref()
        .map(|v| vpn::load_summary(Path::new(&v.config_path)));
    let config_valid = matches!(&summary, Some(Ok(sm)) if sm.privileged_use_errors().is_empty());
    match &summary {
        Some(Ok(sm)) if config_valid => s.push(
            "vpn_config",
            "WireGuard configuration",
            if sm.changes_default_route() {
                StepStatus::Pass
            } else {
                StepStatus::Warn
            },
            if sm.changes_default_route() {
                "Valid full-tunnel configuration.".to_owned()
            } else {
                "Valid, but not a full tunnel: Steam traffic may bypass the VPN.".to_owned()
            },
        ),
        Some(Ok(sm)) => s.push(
            "vpn_config",
            "WireGuard configuration",
            StepStatus::Fail,
            sm.privileged_use_errors().join("; "),
        ),
        Some(Err(e)) => s.push(
            "vpn_config",
            "WireGuard configuration",
            StepStatus::Fail,
            e.clone(),
        ),
        None => s.push(
            "vpn_config",
            "WireGuard configuration",
            StepStatus::Skip,
            "No VPN profile.",
        ),
    }

    // 3 + 4. Interface state and routing.
    s.running("routing", "Inspecting interfaces and routes");
    let iface = vpn_profile.as_ref().map(|v| v.interface_name.clone());
    let iface2 = iface.clone();
    let (interface_up, internet_dev) = state
        .blocking(move |r| {
            let ifs = list_interfaces(r)?;
            let up = iface2
                .as_ref()
                .is_some_and(|n| ifs.iter().any(|i| &i.name == n && i.is_active()));
            Ok((
                up,
                routes::route_get(r, INTERNET_PROBE)
                    .ok()
                    .and_then(|x| x.device),
            ))
        })
        .await?;
    let routed_via_vpn = iface.is_some() && internet_dev == iface;
    if let Some(name) = &iface {
        s.push(
            "interface",
            "WireGuard interface",
            if interface_up {
                StepStatus::Pass
            } else {
                StepStatus::Fail
            },
            if interface_up {
                format!("{name} is up.")
            } else {
                format!("{name} is not up. Connect the profile on the VPN Profiles page.")
            },
        );
        s.push(
            "routing",
            "Default route",
            if routed_via_vpn {
                StepStatus::Pass
            } else {
                StepStatus::Fail
            },
            format!(
                "Internet traffic leaves through {}.",
                internet_dev.as_deref().unwrap_or("an unknown interface")
            ),
        );
    } else {
        s.push(
            "interface",
            "WireGuard interface",
            StepStatus::Skip,
            "Not used by this profile.",
        );
        s.push(
            "routing",
            "Default route",
            StepStatus::Info,
            format!(
                "Internet traffic leaves through {}.",
                internet_dev.as_deref().unwrap_or("an unknown interface")
            ),
        );
    }

    // 5 + 6. Public IP and country (estimate).
    s.running("public_ip", "Querying public IP");
    let public_ip = diagnostics::public_ip(state, true).await;
    let (public_info, exit_country) = match &public_ip {
        Ok(r) => {
            s.push(
                "public_ip",
                "Public IP",
                StepStatus::Pass,
                format!(
                    "{} via {} (ISP: {})",
                    r.info.ip,
                    r.info.provider,
                    r.info.isp.as_deref().unwrap_or("not reported")
                ),
            );
            (Some(r.info.clone()), r.info.country_code.clone())
        }
        Err(e) => {
            s.push("public_ip", "Public IP", StepStatus::Fail, e.to_string());
            (None, None)
        }
    };
    let exit_in_target = match (&exit_country, &target_country) {
        (Some(c), Some(t)) => Some(c.eq_ignore_ascii_case(t)),
        _ => None,
    };
    if is_vpn {
        let detail = match (&exit_country, &target_country) {
            (Some(c), Some(t)) => format!(
                "Provider estimate: {c}. Target: {t}. Geolocation databases can be wrong; treat this as an estimate."
            ),
            (None, _) => "The provider did not report a country.".into(),
            (Some(c), None) => {
                format!("Provider estimate: {c}. No target country set for this profile.")
            }
        };
        let status = match exit_in_target {
            Some(true) => StepStatus::Pass,
            Some(false) => StepStatus::Fail,
            None => StepStatus::Warn,
        };
        s.push("exit_country", "Exit country (estimate)", status, detail);
    } else {
        s.push(
            "exit_country",
            "Public IP country (estimate)",
            StepStatus::Info,
            exit_country.clone().unwrap_or_else(|| "Unknown".into()),
        );
    }

    // 7. DNS leak (routing based).
    let vpn_for_leak = if interface_up { iface.clone() } else { None };
    let leak = state
        .blocking(move |r| {
            let cfg = dns::dns_config(r);
            Ok(dnsleak::assess(
                &cfg.servers,
                vpn_for_leak.as_deref(),
                |ip| routes::route_get(r, ip).ok(),
            ))
        })
        .await?;
    let leak_likely = leak.verdict == LeakVerdict::LeakLikely;
    s.push(
        "dns_leak",
        "DNS leak check",
        match leak.verdict {
            LeakVerdict::NoLeakDetected => StepStatus::Pass,
            LeakVerdict::LeakLikely => StepStatus::Warn,
            LeakVerdict::NotApplicable => StepStatus::Info,
        },
        leak.explanation.clone(),
    );

    // 8. SDR data and relay routing.
    let (sdr_revision, pops_with_relays, target_has_pops, sample_relays) = {
        let guard = state.sdr.read().await;
        match guard.as_ref() {
            Some(l) => {
                let has = target_country
                    .as_deref()
                    .is_some_and(|t| l.config.pops_in_country(t).next().is_some());
                let sample: Vec<IpAddr> = l
                    .config
                    .pops
                    .iter()
                    .filter_map(|p| p.relays.first().map(|r| r.address))
                    .take(6)
                    .collect();
                (
                    l.config.revision,
                    l.config.pops.iter().filter(|p| p.has_relays()).count(),
                    has,
                    sample,
                )
            }
            None => (None, 0, false, Vec::new()),
        }
    };
    if sdr_revision.is_none() && pops_with_relays == 0 {
        s.push(
            "sdr",
            "Valve SDR data",
            StepStatus::Fail,
            "SDR configuration not loaded; refresh it on the Server Regions page.",
        );
    } else {
        s.push(
            "sdr",
            "Valve SDR data",
            StepStatus::Pass,
            format!(
                "Revision {}: {pops_with_relays} POPs publish relay addresses.",
                sdr_revision
                    .map(|r| r.to_string())
                    .unwrap_or_else(|| "unknown".into())
            ),
        );
    }
    let relay_devices = state
        .blocking(move |r| {
            Ok(sample_relays
                .iter()
                .filter_map(|ip| routes::route_get(r, *ip).ok().and_then(|x| x.device))
                .collect::<Vec<_>>())
        })
        .await?;
    let relay_dev = relay_devices.first().cloned();
    let all_same = relay_devices.iter().all(|d| Some(d) == relay_dev.as_ref());
    if is_vpn {
        let ok = all_same && relay_dev.is_some() && relay_dev == iface;
        s.push(
            "relay_routing",
            "Route to Valve relays",
            if ok {
                StepStatus::Pass
            } else {
                StepStatus::Fail
            },
            format!(
                "Relay traffic would leave through {}.",
                relay_dev.as_deref().unwrap_or("unknown")
            ),
        );
    } else {
        s.push(
            "relay_routing",
            "Route to Valve relays",
            StepStatus::Info,
            format!(
                "Relay traffic would leave through {}.",
                relay_dev.as_deref().unwrap_or("unknown")
            ),
        );
    }

    // 9. Baseline connectivity.
    s.running("baseline", "Measuring baseline latency");
    let mut baseline_targets: Vec<(String, IpAddr)> = vec![
        ("Cloudflare 1.1.1.1".into(), INTERNET_PROBE),
        ("Google 8.8.8.8".into(), IpAddr::from([8, 8, 8, 8])),
    ];
    if let Some(Ok(sm)) = &summary
        && let Some(host) = sm.peers.iter().find_map(|p| p.endpoint_host.clone())
        && let Ok(ip) = diagnostics::resolve_target(&host).await
    {
        baseline_targets.push((format!("VPN endpoint {host}"), ip));
    }
    let baseline = state
        .blocking(move |r| {
            let mut out = Vec::new();
            for (label, ip) in baseline_targets {
                let egress = routes::route_get(r, ip).ok().and_then(|x| x.device);
                if let Ok(p) = run_ping(r, ip, 5, 200) {
                    out.push(PingResponseLite {
                        label,
                        target: ip,
                        egress_interface: egress,
                        stats: p.stats,
                    });
                }
            }
            Ok(out)
        })
        .await?;
    let bad = baseline.iter().any(|b| b.stats.packet_loss_pct >= 100.0);
    s.push(
        "baseline",
        "Baseline connectivity",
        if baseline.is_empty() || bad {
            StepStatus::Warn
        } else {
            StepStatus::Pass
        },
        baseline
            .iter()
            .map(|b| {
                format!(
                    "{}: {}",
                    b.label,
                    b.stats
                        .avg_ms
                        .map(|v| format!("{v:.0} ms"))
                        .unwrap_or_else(|| "no reply".into())
                )
            })
            .collect::<Vec<_>>()
            .join(" · "),
    );

    // 10. POP latency sweep.
    s.running("pop_latency", "Pinging one relay per Valve POP");
    let pop_latencies = match diagnostics::ping_pops(state, None, target_country.as_deref()).await {
        Ok(v) => {
            let answered = v.iter().filter(|p| p.stats.avg_ms.is_some()).count();
            s.push(
                "pop_latency",
                "Valve POP latency (ICMP)",
                if answered > 0 {
                    StepStatus::Pass
                } else {
                    StepStatus::Fail
                },
                format!("{answered} of {} POPs answered.", v.len()),
            );
            v
        }
        Err(e) => {
            s.push(
                "pop_latency",
                "Valve POP latency (ICMP)",
                StepStatus::Warn,
                e.to_string(),
            );
            Vec::new()
        }
    };

    let verdict = verdict::evaluate(&VerdictInputs {
        profile_type: &profile.profile_type,
        target_country: target_country.as_deref(),
        vpn_profile_present: vpn_profile.is_some(),
        vpn_config_valid: config_valid,
        interface_up,
        routed_via_vpn,
        exit_country: exit_country.as_deref(),
        dns_leak_likely: leak_likely,
        target_has_pops,
        pops: &pop_latencies,
    });

    let answers = MatchmakingAnswers {
        public_ip: public_info,
        vpn_connected: iface.as_ref().map(|_| interface_up),
        vpn_interface: iface.clone(),
        exit_in_target_country: exit_in_target,
        sdr_revision,
        sdr_pops_with_relays: pops_with_relays,
        target_country_has_pops: target_has_pops,
        pop_latencies,
        relay_egress_interface: relay_dev,
        relay_usage_note: "The route shows which interface relay traffic would use. Which relay CS2 actually uses can be observed with the opt-in relay counters on the Firewall page.".into(),
        game_server_location: "Unknown — Steam Datagram Relay hides the game server's address. Use the in-game console and record what it shows in Match History.".into(),
        in_game_latency: "Not measurable from outside the game. Read it from the CS2 scoreboard or net graph and record it in Match History.".into(),
        routed_through_target: if is_vpn { Some(routed_via_vpn && exit_in_target == Some(true)) } else { None },
    };

    let mut report = MatchmakingReport {
        report_id: 0,
        profile,
        vpn_profile,
        target_country,
        generated_at: Utc::now(),
        steps: s.steps,
        answers,
        dns_leak: Some(leak),
        baseline,
        verdict,
        disclaimer: DISCLAIMER,
    };
    let json = serde_json::to_string(&report).map_err(|e| AppError::Internal(e.to_string()))?;
    let level = serde_json::to_value(report.verdict.level)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned));
    report.report_id = state
        .db
        .insert_report(
            "matchmaking",
            Some(report.profile.id),
            level.as_deref(),
            &json,
        )
        .await?;
    let _ = app.emit(
        "diagnostics:progress",
        ProgressEvent {
            run: "matchmaking",
            step: "done",
            status: StepStatus::Info,
            detail: "complete".into(),
        },
    );
    Ok(report)
}
