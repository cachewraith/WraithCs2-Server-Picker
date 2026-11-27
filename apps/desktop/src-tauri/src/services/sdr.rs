//! SDR configuration lifecycle: cache, refresh, DB sync, region views.

use std::collections::HashSet;

use chrono::Utc;
use serde::Deserialize;
use wraith_core::geo::{haversine_km, min_fibre_rtt_ms};
use wraith_database::regions::{PopRecord, RelayRecord, SnapshotRecord};
use wraith_sdr::{SDR_CONFIG_URL, SdrConfig, diff_configs, fetch_sdr_config, save_cache};

use crate::errors::{AppError, AppResult};
use crate::models::{NearPop, PopView, RegionsView, RelayView, SdrStatus, TargetRegionView};
use crate::state::{AppState, LoadedSdr};

const TARGET_REGIONS_JSON: &str = include_str!("../../../../../data/regions/target-regions.json");

#[derive(Deserialize)]
struct TargetFile {
    regions: Vec<TargetRegion>,
}

#[derive(Deserialize, Clone)]
pub struct TargetRegion {
    pub id: String,
    pub name: String,
    pub country_code: String,
    pub reference_cities: Vec<ReferenceCity>,
}

#[derive(Deserialize, Clone)]
pub struct ReferenceCity {
    pub name: String,
    pub lat: f64,
    pub lon: f64,
}

/// Target regions from `data/regions/target-regions.json`.
pub fn target_regions() -> Vec<TargetRegion> {
    serde_json::from_str::<TargetFile>(TARGET_REGIONS_JSON)
        .map(|f| f.regions)
        .unwrap_or_default()
}

/// Reference point for a country, if we have one.
pub fn reference_point(country: &str) -> Option<ReferenceCity> {
    target_regions()
        .into_iter()
        .find(|r| r.country_code == country)
        .and_then(|r| r.reference_cities.into_iter().next())
}

/// Current status.
pub async fn status(state: &AppState) -> SdrStatus {
    let sdr = state.sdr.read().await;
    let last_error = state.sdr_last_error.read().await.clone();
    let last_diff = state.sdr_last_diff.read().await.clone();
    match sdr.as_ref() {
        None => SdrStatus {
            loaded: false,
            last_error,
            last_diff,
            ..SdrStatus::default()
        },
        Some(l) => SdrStatus {
            loaded: true,
            from_cache: l.from_cache,
            revision: l.config.revision,
            fetched_at: Some(l.fetched_at),
            sha256: Some(l.sha256.clone()),
            source_url: Some(l.source_url.clone()),
            pop_count: l.config.pops.len(),
            relay_count: l.config.relay_count(),
            pops_with_relays: l.config.pops.iter().filter(|p| p.has_relays()).count(),
            warnings: l.config.warnings.clone(),
            unknown_top_level: l.config.unknown_top_level.clone(),
            last_error,
            last_diff,
        },
    }
}

/// Download, validate, diff, cache and persist the config.
pub async fn refresh(state: &AppState) -> AppResult<SdrStatus> {
    match fetch_sdr_config(&state.http, SDR_CONFIG_URL).await {
        Ok((snapshot, config)) => {
            let diff = state
                .sdr
                .read()
                .await
                .as_ref()
                .map(|old| diff_configs(&old.config, &config));
            save_cache(&state.paths.sdr_cache_file(), &snapshot)?;
            let changes_json = serde_json::to_string(&diff).unwrap_or_else(|_| "{}".into());
            let records = pop_records(&config);
            state
                .db
                .sync_sdr(
                    SDR_CONFIG_URL,
                    &SnapshotRecord {
                        revision: config.revision.and_then(|r| i64::try_from(r).ok()),
                        sha256: &snapshot.sha256,
                        source_url: &snapshot.source_url,
                        fetched_at: snapshot.fetched_at,
                        changes_json: &changes_json,
                    },
                    &records,
                )
                .await?;
            *state.sdr.write().await = Some(LoadedSdr::from_snapshot(&snapshot, config, false));
            *state.sdr_last_error.write().await = None;
            *state.sdr_last_diff.write().await = diff;
            Ok(status(state).await)
        }
        Err(e) => {
            tracing::warn!("SDR refresh failed: {e}");
            *state.sdr_last_error.write().await = Some(e.to_string());
            Err(e.into())
        }
    }
}

/// Refresh only if the loaded data is older than the configured interval.
pub async fn refresh_if_stale(state: &AppState) {
    let hours = state.settings.read().await.sdr_refresh_hours;
    if hours == 0 {
        return;
    }
    let stale = match state.sdr.read().await.as_ref() {
        None => true,
        Some(l) => Utc::now() - l.fetched_at > chrono::Duration::hours(i64::from(hours)),
    };
    if stale {
        let _ = refresh(state).await;
    } else if state
        .db
        .latest_sdr_snapshot()
        .await
        .ok()
        .flatten()
        .is_none()
    {
        // Cache exists but DB is empty (fresh DB): sync from cache without network.
        if let Some(l) = state.sdr.read().await.as_ref() {
            let records = pop_records(&l.config);
            let _ = state
                .db
                .sync_sdr(
                    &l.source_url,
                    &SnapshotRecord {
                        revision: l.config.revision.and_then(|r| i64::try_from(r).ok()),
                        sha256: &l.sha256,
                        source_url: &l.source_url,
                        fetched_at: l.fetched_at,
                        changes_json: "{}",
                    },
                    &records,
                )
                .await;
        }
    }
}

fn pop_records(config: &SdrConfig) -> Vec<PopRecord> {
    config
        .pops
        .iter()
        .map(|p| PopRecord {
            code: p.code.clone(),
            description: p.description.clone(),
            country_code: p.location.country_code.clone(),
            country_name: p.location.country_name.clone(),
            city: p.location.city.clone(),
            latitude: p.latitude,
            longitude: p.longitude,
            tier: p.tier,
            partners: p.partners,
            location_confidence: p.location.confidence.as_str().to_owned(),
            relays: p
                .relays
                .iter()
                .map(|r| RelayRecord {
                    ip_address: r.address.to_string(),
                    cidr: format!(
                        "{}/{}",
                        r.address,
                        if r.address.is_ipv4() { 32 } else { 128 }
                    ),
                    port_min: r.port_min.map(i64::from),
                    port_max: r.port_max.map(i64::from),
                })
                .collect(),
        })
        .collect()
}

/// Region browser view built from the loaded config.
pub async fn regions_view(state: &AppState) -> AppResult<RegionsView> {
    let status = status(state).await;
    let guard = state.sdr.read().await;
    let Some(loaded) = guard.as_ref() else {
        return Ok(RegionsView {
            sdr: status,
            pops: Vec::new(),
            targets: Vec::new(),
        });
    };
    let cfg = &loaded.config;
    let pops = cfg
        .pops
        .iter()
        .map(|p| PopView {
            code: p.code.clone(),
            description: p.description.clone(),
            aliases: p.aliases.clone(),
            country_code: p.location.country_code.clone(),
            country_name: p.location.country_name.clone(),
            region: p.location.region.clone(),
            city: p.location.city.clone(),
            site: p.location.site.clone(),
            provider: p.location.provider.clone(),
            location_confidence: p.location.confidence,
            latitude: p.latitude,
            longitude: p.longitude,
            tier: p.tier,
            partners: p.partners,
            relays: p
                .relays
                .iter()
                .map(|r| RelayView {
                    address: r.address,
                    cidr: format!(
                        "{}/{}",
                        r.address,
                        if r.address.is_ipv4() { 32 } else { 128 }
                    ),
                    port_min: r.port_min,
                    port_max: r.port_max,
                })
                .collect(),
            source: loaded.source_url.clone(),
            last_updated: loaded.fetched_at,
        })
        .collect();

    let targets = target_regions()
        .into_iter()
        .map(|t| {
            let in_country: Vec<String> = cfg.pops_in_country(&t.country_code).map(|p| p.code.clone()).collect();
            let mut nearest: Vec<NearPop> = Vec::new();
            let mut seen = HashSet::new();
            for city in &t.reference_cities {
                for (p, km) in cfg.nearest_pops(city.lat, city.lon).into_iter().filter(|(p, _)| p.has_relays()).take(5) {
                    if seen.insert(p.code.clone()) {
                        nearest.push(NearPop {
                            code: p.code.clone(),
                            description: p.description.clone(),
                            country_code: p.location.country_code.clone(),
                            distance_km: km.round(),
                            min_fibre_rtt_ms: (min_fibre_rtt_ms(km) * 10.0).round() / 10.0,
                            reference_city: city.name.clone(),
                        });
                    }
                }
            }
            nearest.sort_by(|a, b| a.distance_km.total_cmp(&b.distance_km));
            nearest.truncate(6);
            let note = if in_country.is_empty() {
                format!(
                    "Valve's SDR configuration (revision {}) lists no POP located in {}. Connections made from {} can only be relayed through POPs elsewhere; the nearest published ones are listed by straight-line distance.",
                    cfg.revision.map(|r| r.to_string()).unwrap_or_else(|| "unknown".into()),
                    t.name,
                    t.name
                )
            } else {
                format!("Valve publishes {} POP(s) in {}: {}.", in_country.len(), t.name, in_country.join(", "))
            };
            TargetRegionView { id: t.id, name: t.name, country_code: t.country_code, pops_in_country: in_country, nearest, note }
        })
        .collect();
    Ok(RegionsView {
        sdr: status,
        pops,
        targets,
    })
}

/// Distance from a country's reference point to a POP, if both are known.
pub fn distance_to(country: &str, lat: Option<f64>, lon: Option<f64>) -> Option<f64> {
    let r = reference_point(country)?;
    Some(haversine_km(r.lat, r.lon, lat?, lon?))
}

/// Resolve POP codes to relay addresses (unknown codes are an error).
pub async fn relays_for(
    state: &AppState,
    codes: &[String],
) -> AppResult<Vec<(String, std::net::IpAddr)>> {
    let guard = state.sdr.read().await;
    let cfg = &guard
        .as_ref()
        .ok_or_else(|| {
            AppError::Unavailable(
                "SDR configuration not loaded yet; refresh it on the Server Regions page".into(),
            )
        })?
        .config;
    let mut out = Vec::new();
    for code in codes {
        let pop = cfg
            .pop(code)
            .ok_or_else(|| AppError::Invalid(format!("unknown POP code {code:?}")))?;
        out.extend(pop.relays.iter().map(|r| (pop.code.clone(), r.address)));
    }
    Ok(out)
}
