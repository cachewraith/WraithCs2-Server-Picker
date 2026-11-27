use tauri::State;
use wraith_core::validate::Hostname;
use wraith_database::measurements::Measurement;
use wraith_database::reports::DiagnosticReportRow;
use wraith_network::dns;
use wraith_network::interfaces::{NetInterface, list_interfaces};
use wraith_network::mtr::{self as mtr, MtrHop};
use wraith_network::routes::{self, RouteLookup};
use wraith_network::traceroute::{self as traceroute, Hop};

use crate::errors::AppResult;
use crate::models::{DnsLookupResult, PingResponse, PopLatency, QuickDiagnostics, RouteOverview};
use crate::services::diagnostics;
use crate::state::AppState;

#[tauri::command]
pub async fn run_ping(
    state: State<'_, AppState>,
    target: String,
    target_type: String,
    count: Option<u32>,
) -> AppResult<PingResponse> {
    diagnostics::ping(&state, &target, &target_type, None, count).await
}

#[tauri::command]
pub async fn run_traceroute(state: State<'_, AppState>, target: String) -> AppResult<Vec<Hop>> {
    let ip = diagnostics::resolve_target(&target).await?;
    state
        .blocking(move |r| Ok(traceroute::run_traceroute(r, ip, 30)?))
        .await
}

#[tauri::command]
pub async fn run_mtr(state: State<'_, AppState>, target: String) -> AppResult<Vec<MtrHop>> {
    let ip = diagnostics::resolve_target(&target).await?;
    state.blocking(move |r| Ok(mtr::run_mtr(r, ip, 10)?)).await
}

#[tauri::command]
pub async fn dns_lookup(state: State<'_, AppState>, host: String) -> AppResult<DnsLookupResult> {
    let h = Hostname::parse(host.trim())?;
    let addresses = dns::lookup(&h).await?;
    let cfg = state.blocking(|r| Ok(dns::dns_config(r))).await?;
    Ok(DnsLookupResult {
        host: h.to_string(),
        addresses,
        dns: cfg,
    })
}

#[tauri::command]
pub async fn get_routes(state: State<'_, AppState>) -> AppResult<RouteOverview> {
    state
        .blocking(|r| {
            Ok(RouteOverview {
                default_routes: routes::default_routes(r)?,
                main_table: routes::main_routes(r)?,
                rules: routes::rules(r).unwrap_or_default(),
            })
        })
        .await
}

#[tauri::command]
pub async fn route_lookup(state: State<'_, AppState>, target: String) -> AppResult<RouteLookup> {
    let ip = diagnostics::resolve_target(&target).await?;
    state.blocking(move |r| Ok(routes::route_get(r, ip)?)).await
}

#[tauri::command]
pub async fn get_interfaces(state: State<'_, AppState>) -> AppResult<Vec<NetInterface>> {
    state.blocking(|r| Ok(list_interfaces(r)?)).await
}

#[tauri::command]
pub async fn ping_pops(
    state: State<'_, AppState>,
    codes: Option<Vec<String>>,
) -> AppResult<Vec<PopLatency>> {
    let target = state.settings.read().await.target_country.clone();
    diagnostics::ping_pops(&state, codes, Some(&target)).await
}

#[tauri::command]
pub async fn run_quick_diagnostics(state: State<'_, AppState>) -> AppResult<QuickDiagnostics> {
    diagnostics::quick(&state, Vec::new()).await
}

#[tauri::command]
pub async fn get_measurements(
    state: State<'_, AppState>,
    target: Option<String>,
    limit: Option<i64>,
) -> AppResult<Vec<Measurement>> {
    Ok(state
        .db
        .recent_measurements(target.as_deref(), limit.unwrap_or(200))
        .await?)
}

#[tauri::command]
pub async fn get_latest_report(
    state: State<'_, AppState>,
    kind: Option<String>,
) -> AppResult<Option<DiagnosticReportRow>> {
    Ok(state.db.latest_report(kind.as_deref()).await?)
}

#[tauri::command]
pub async fn list_reports(
    state: State<'_, AppState>,
    limit: Option<i64>,
) -> AppResult<Vec<DiagnosticReportRow>> {
    Ok(state.db.list_reports(limit.unwrap_or(50)).await?)
}
