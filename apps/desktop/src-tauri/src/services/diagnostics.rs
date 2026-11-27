//! Ping / traceroute / mtr / DNS orchestration and persistence.

use std::net::IpAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};

use chrono::Utc;
use futures_util::stream::{self, StreamExt};
use wraith_core::exec::CommandRunner;
use wraith_core::validate::{Target, parse_ip};
use wraith_database::measurements::NewMeasurement;
use wraith_network::ping::run_ping;
use wraith_network::{dns, routes};

use crate::errors::{AppError, AppResult};
use crate::models::{PingResponse, PingResponseLite, PopLatency, QuickDiagnostics};
use crate::services::system::INTERNET_PROBE;
use crate::state::{AppState, CachedPublicIp};

/// Minimum time between two full POP sweeps (avoid hammering relays).
pub const POP_SWEEP_COOLDOWN: Duration = Duration::from_secs(20);
const POP_SWEEP_CONCURRENCY: usize = 8;
const POP_PING_COUNT: u32 = 4;

pub const TARGET_TYPES: [&str; 6] = [
    "dns_resolver",
    "vpn_endpoint",
    "sdr_relay",
    "custom",
    "gateway",
    "monitor",
];

/// One relay chosen to represent a POP in a sweep.
struct PopTarget {
    code: String,
    description: Option<String>,
    country_code: Option<String>,
    relay: IpAddr,
    distance_km: Option<f64>,
}

/// Resolve user input (IP literal or hostname) to one IP.
pub async fn resolve_target(input: &str) -> AppResult<IpAddr> {
    match Target::parse(input.trim())? {
        Target::Ip(ip) => Ok(ip),
        Target::Host(h) => {
            let ips = dns::lookup(&h).await?;
            ips.iter()
                .find(|i| i.is_ipv4())
                .or_else(|| ips.first())
                .copied()
                .ok_or_else(|| AppError::Unavailable(format!("{h} did not resolve")))
        }
    }
}

/// Ping once and store the measurement.
pub async fn ping(
    state: &AppState,
    input: &str,
    target_type: &str,
    pop_code: Option<String>,
    count: Option<u32>,
) -> AppResult<PingResponse> {
    if !TARGET_TYPES.contains(&target_type) {
        return Err(AppError::Invalid(format!(
            "unknown target type {target_type:?}"
        )));
    }
    let resolved = resolve_target(input).await?;
    let pop_code = match pop_code {
        Some(c) => Some(c),
        None => sdr_pop_for(state, resolved).await,
    };
    let count = count
        .unwrap_or(state.settings.read().await.ping_count)
        .clamp(3, 50);
    let (result, egress) = state
        .blocking(move |r| {
            let egress = routes::route_get(r, resolved).ok().and_then(|x| x.device);
            Ok((run_ping(r, resolved, count, 200)?, egress))
        })
        .await?;
    let measurement_id = state
        .db
        .insert_measurement(&NewMeasurement {
            target: &resolved.to_string(),
            target_type,
            pop_code: pop_code.as_deref(),
            stats: &result.stats,
            interface_name: egress.as_deref(),
            vpn_profile_id: None,
        })
        .await?;
    Ok(PingResponse {
        input: input.trim().to_owned(),
        resolved,
        target_type: target_type.to_owned(),
        pop_code,
        egress_interface: egress,
        result,
        measurement_id,
    })
}

async fn sdr_pop_for(state: &AppState, ip: IpAddr) -> Option<String> {
    let guard = state.sdr.read().await;
    guard
        .as_ref()
        .and_then(|l| l.config.relay_index().get(&ip).map(|c| (*c).to_owned()))
}

/// Ping one relay of every POP (or of the given POPs). Rate limited.
pub async fn ping_pops(
    state: &AppState,
    codes: Option<Vec<String>>,
    target_country: Option<&str>,
) -> AppResult<Vec<PopLatency>> {
    {
        let mut last = state.last_pop_sweep.lock().await;
        if let Some(t) = *last {
            let elapsed = t.elapsed();
            if elapsed < POP_SWEEP_COOLDOWN {
                return Err(AppError::Conflict(format!(
                    "a POP sweep ran {}s ago; wait {}s to avoid excessive probing",
                    elapsed.as_secs(),
                    (POP_SWEEP_COOLDOWN - elapsed).as_secs()
                )));
            }
        }
        *last = Some(Instant::now());
    }
    let targets: Vec<PopTarget> = {
        let guard = state.sdr.read().await;
        let cfg = &guard
            .as_ref()
            .ok_or_else(|| {
                AppError::Unavailable("SDR configuration not loaded; refresh it first".into())
            })?
            .config;
        cfg.pops
            .iter()
            .filter(|p| p.has_relays())
            .filter(|p| codes.as_ref().is_none_or(|c| c.contains(&p.code)))
            .filter_map(|p| {
                let relay = p
                    .relays
                    .iter()
                    .find(|r| r.address.is_ipv4())
                    .or_else(|| p.relays.first())?;
                Some(PopTarget {
                    code: p.code.clone(),
                    description: p.description.clone(),
                    country_code: p.location.country_code.clone(),
                    relay: relay.address,
                    distance_km: target_country
                        .and_then(|c| crate::services::sdr::distance_to(c, p.latitude, p.longitude))
                        .map(f64::round),
                })
            })
            .collect()
    };
    let runner: Arc<dyn CommandRunner> = Arc::clone(&state.runner);
    let results: Vec<PopLatency> = stream::iter(targets)
        .map(|t| {
            let runner = Arc::clone(&runner);
            async move {
                let relay = t.relay;
                let out = tokio::task::spawn_blocking(move || {
                    let egress = routes::route_get(runner.as_ref(), relay)
                        .ok()
                        .and_then(|x| x.device);
                    run_ping(runner.as_ref(), relay, POP_PING_COUNT, 200).map(|p| (p, egress))
                })
                .await;
                match out {
                    Ok(Ok((p, egress))) => Some(PopLatency {
                        code: t.code,
                        description: t.description,
                        country_code: t.country_code,
                        relay,
                        egress_interface: egress,
                        stats: p.stats,
                        distance_to_target_km: t.distance_km,
                    }),
                    _ => None,
                }
            }
        })
        .buffer_unordered(POP_SWEEP_CONCURRENCY)
        .filter_map(|x| async move { x })
        .collect()
        .await;
    let mut results = results;
    results.sort_by(|a, b| {
        a.stats
            .avg_ms
            .unwrap_or(f64::MAX)
            .total_cmp(&b.stats.avg_ms.unwrap_or(f64::MAX))
    });

    let relay_strings: Vec<String> = results.iter().map(|r| r.relay.to_string()).collect();
    let items: Vec<NewMeasurement<'_>> = results
        .iter()
        .zip(&relay_strings)
        .map(|(r, ip)| NewMeasurement {
            target: ip,
            target_type: "sdr_relay",
            pop_code: Some(&r.code),
            stats: &r.stats,
            interface_name: r.egress_interface.as_deref(),
            vpn_profile_id: None,
        })
        .collect();
    state.db.insert_measurements(&items).await?;
    Ok(results)
}

/// Fetch public IP (cached for 60 s unless forced).
pub async fn public_ip(state: &AppState, force: bool) -> AppResult<crate::models::PublicIpResult> {
    if !force
        && let Some(c) = state.public_ip.read().await.as_ref()
        && c.at.elapsed() < Duration::from_secs(60)
    {
        return Ok(crate::models::PublicIpResult {
            info: c.info.clone(),
            fetched_at: c.fetched_at,
            cached: true,
        });
    }
    let provider = state.settings.read().await.geolocation_provider;
    let schema = match provider {
        wraith_config::GeoProvider::Ipinfo => wraith_network::publicip::ProviderSchema::Ipinfo,
        wraith_config::GeoProvider::IfconfigCo => {
            wraith_network::publicip::ProviderSchema::IfconfigCo
        }
        wraith_config::GeoProvider::IpapiCo => wraith_network::publicip::ProviderSchema::IpapiCo,
    };
    let info = wraith_network::publicip::fetch_public_ip(
        &state.http,
        provider.url(),
        schema,
        provider.label(),
    )
    .await?;
    let fetched_at = Utc::now();
    *state.public_ip.write().await = Some(CachedPublicIp {
        info: info.clone(),
        fetched_at,
        at: Instant::now(),
    });
    Ok(crate::models::PublicIpResult {
        info,
        fetched_at,
        cached: false,
    })
}

/// Ping the standard resolvers (and an extra target) and store a report.
pub async fn quick(
    state: &AppState,
    extra: Vec<(String, IpAddr, &'static str)>,
) -> AppResult<QuickDiagnostics> {
    let mut targets: Vec<(String, IpAddr, &'static str)> = vec![
        (
            "Cloudflare DNS 1.1.1.1".into(),
            IpAddr::from([1, 1, 1, 1]),
            "dns_resolver",
        ),
        (
            "Google DNS 8.8.8.8".into(),
            IpAddr::from([8, 8, 8, 8]),
            "dns_resolver",
        ),
    ];
    targets.extend(extra);
    let count = state.settings.read().await.ping_count;
    let t2 = targets.clone();
    let (results, route) = state
        .blocking(move |r| {
            let mut out = Vec::new();
            for (label, ip, _) in &t2 {
                let egress = routes::route_get(r, *ip).ok().and_then(|x| x.device);
                let p = run_ping(r, *ip, count, 200)?;
                out.push(PingResponseLite {
                    label: label.clone(),
                    target: *ip,
                    egress_interface: egress,
                    stats: p.stats,
                });
            }
            Ok((out, routes::route_get(r, INTERNET_PROBE).ok()))
        })
        .await?;
    let ips: Vec<String> = results.iter().map(|r| r.target.to_string()).collect();
    let items: Vec<NewMeasurement<'_>> = results
        .iter()
        .zip(&ips)
        .zip(&targets)
        .map(|((r, ip), t)| NewMeasurement {
            target: ip,
            target_type: t.2,
            pop_code: None,
            stats: &r.stats,
            interface_name: r.egress_interface.as_deref(),
            vpn_profile_id: None,
        })
        .collect();
    state.db.insert_measurements(&items).await?;
    let generated_at = Utc::now();
    let mut report = QuickDiagnostics {
        report_id: 0,
        generated_at,
        results,
        route_to_internet: route,
    };
    let json = serde_json::to_string(&report).map_err(|e| AppError::Internal(e.to_string()))?;
    let worst = report
        .results
        .iter()
        .map(|r| r.stats.packet_loss_pct)
        .fold(0.0, f64::max);
    let verdict = if worst >= 100.0 {
        "unreachable"
    } else if worst > 2.0 {
        "degraded"
    } else {
        "ok"
    };
    report.report_id = state
        .db
        .insert_report("quick", None, Some(verdict), &json)
        .await?;
    Ok(report)
}

/// Parse an IP from the UI (helper for commands).
pub fn ip_arg(s: &str) -> AppResult<IpAddr> {
    Ok(parse_ip(s.trim())?)
}
