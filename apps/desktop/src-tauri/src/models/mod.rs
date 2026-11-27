//! Data transfer objects returned to the frontend. Mirrored in
//! `apps/desktop/src/lib/types/api.ts` — keep both in sync.

use std::net::IpAddr;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use wraith_config::AppPaths;
use wraith_core::Confidence;
use wraith_core::privileged::FirewallPlan;
use wraith_core::stats::LatencyStats;
use wraith_database::profiles::RegionProfile;
use wraith_database::vpn::VpnProfile;
use wraith_firewall::AppTableState;
use wraith_network::deps::DependencyReport;
use wraith_network::dns::DnsConfig;
use wraith_network::dnsleak::DnsLeakReport;
use wraith_network::interfaces::{InterfaceAddress, NetInterface};
use wraith_network::ping::PingResult;
use wraith_network::processes::GameProcesses;
use wraith_network::publicip::PublicIpInfo;
use wraith_network::routes::{Route, RouteLookup, Rule};
use wraith_sdr::SdrDiff;
use wraith_vpn::WgConfigSummary;

use crate::services::privileged::HelperInfo;

#[derive(Debug, Clone, Serialize)]
pub struct AppInfo {
    pub version: &'static str,
    pub paths: AppPaths,
    pub helper: HelperInfo,
    pub dependencies: DependencyReport,
    pub userns_available: bool,
    pub settings_warning: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct WireGuardInterface {
    pub name: String,
    pub up: bool,
    pub addresses: Vec<InterfaceAddress>,
    /// Profile id if this interface belongs to an imported profile.
    pub profile_id: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SystemStatus {
    pub interfaces: Vec<NetInterface>,
    pub default_routes: Vec<Route>,
    /// Interface that currently carries traffic to the internet (route to 1.1.1.1).
    pub internet_interface: Option<String>,
    pub internet_gateway: Option<IpAddr>,
    pub wireguard: Vec<WireGuardInterface>,
    /// WireGuard interface that carries internet traffic (full tunnel), if any.
    pub vpn_full_tunnel: Option<String>,
    pub processes: GameProcesses,
    pub dns: DnsConfig,
    pub collected_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PublicIpResult {
    pub info: PublicIpInfo,
    pub fetched_at: DateTime<Utc>,
    pub cached: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct PingResponse {
    pub input: String,
    pub resolved: IpAddr,
    pub target_type: String,
    pub pop_code: Option<String>,
    pub egress_interface: Option<String>,
    pub result: PingResult,
    pub measurement_id: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct PopLatency {
    pub code: String,
    pub description: Option<String>,
    pub country_code: Option<String>,
    pub relay: IpAddr,
    pub egress_interface: Option<String>,
    pub stats: LatencyStats,
    /// Great-circle distance from the target country's reference city.
    pub distance_to_target_km: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct RouteOverview {
    pub default_routes: Vec<Route>,
    pub main_table: Vec<Route>,
    pub rules: Vec<Rule>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DnsLookupResult {
    pub host: String,
    pub addresses: Vec<IpAddr>,
    pub dns: DnsConfig,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct SdrStatus {
    pub loaded: bool,
    pub from_cache: bool,
    pub revision: Option<u64>,
    pub fetched_at: Option<DateTime<Utc>>,
    pub sha256: Option<String>,
    pub source_url: Option<String>,
    pub pop_count: usize,
    pub relay_count: usize,
    pub pops_with_relays: usize,
    pub warnings: Vec<String>,
    pub unknown_top_level: Vec<String>,
    pub last_error: Option<String>,
    pub last_diff: Option<SdrDiff>,
}

#[derive(Debug, Clone, Serialize)]
pub struct RelayView {
    pub address: IpAddr,
    pub cidr: String,
    pub port_min: Option<u16>,
    pub port_max: Option<u16>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PopView {
    pub code: String,
    pub description: Option<String>,
    pub aliases: Vec<String>,
    pub country_code: Option<String>,
    pub country_name: Option<String>,
    pub region: Option<String>,
    pub city: Option<String>,
    pub site: Option<String>,
    pub provider: Option<String>,
    pub location_confidence: Confidence,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    pub tier: Option<i64>,
    pub partners: Option<i64>,
    pub relays: Vec<RelayView>,
    pub source: String,
    pub last_updated: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize)]
pub struct NearPop {
    pub code: String,
    pub description: Option<String>,
    pub country_code: Option<String>,
    pub distance_km: f64,
    pub min_fibre_rtt_ms: f64,
    pub reference_city: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct TargetRegionView {
    pub id: String,
    pub name: String,
    pub country_code: String,
    pub pops_in_country: Vec<String>,
    pub nearest: Vec<NearPop>,
    pub note: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct RegionsView {
    pub sdr: SdrStatus,
    pub pops: Vec<PopView>,
    pub targets: Vec<TargetRegionView>,
}

#[derive(Debug, Clone, Serialize)]
pub struct VpnRuntime {
    pub interface_exists: bool,
    pub up: bool,
    pub addresses: Vec<InterfaceAddress>,
    pub carries_internet: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct VpnProfileView {
    pub profile: VpnProfile,
    pub summary: Option<WgConfigSummary>,
    pub config_error: Option<String>,
    pub runtime: VpnRuntime,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ImportVpnRequest {
    pub source_path: String,
    pub name: String,
    pub interface_name: String,
    pub provider: Option<String>,
    pub expected_country: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ConnectPreview {
    pub profile_id: i64,
    pub interface: String,
    pub endpoint: Option<String>,
    pub changes_default_route: bool,
    pub changes_dns: bool,
    pub dns_servers: Vec<IpAddr>,
    pub allowed_ips: Vec<String>,
    pub blockers: Vec<String>,
    pub warnings: Vec<String>,
    pub helper: HelperInfo,
}

#[derive(Debug, Clone, Serialize)]
pub struct VpnVerification {
    pub interface_up: bool,
    pub internet_interface: Option<String>,
    pub routed_through_vpn: bool,
    pub public_ip: Option<PublicIpResult>,
    pub public_ip_error: Option<String>,
    pub exit_country_matches_expected: Option<bool>,
    pub connectivity: Option<LatencyStats>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ConnectResult {
    pub log: String,
    pub verification: VpnVerification,
}

#[derive(Debug, Clone, Deserialize)]
pub struct FirewallRequest {
    #[serde(default)]
    pub observe_pops: Vec<String>,
    #[serde(default)]
    pub block_pops: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SyntaxCheck {
    pub performed: bool,
    pub ok: bool,
    pub method: String,
    pub message: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct FirewallPreview {
    pub plan: FirewallPlan,
    pub script: String,
    pub script_sha256: String,
    pub observe_count: usize,
    pub block_count: usize,
    pub observe_pops: Vec<String>,
    pub block_pops: Vec<String>,
    pub protected: Vec<IpAddr>,
    pub syntax_check: SyntaxCheck,
    pub dry_run: bool,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ObservedRelay {
    pub address: IpAddr,
    pub pop_code: Option<String>,
    pub packets: Option<u64>,
    pub bytes: Option<u64>,
    pub blocked: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct FirewallInspectView {
    pub tables: Vec<(String, String)>,
    pub app_table: AppTableState,
    pub relays: Vec<ObservedRelay>,
    pub inspected_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize)]
pub struct FirewallApplyResult {
    pub dry_run: bool,
    pub change_id: i64,
    pub script: String,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum StepStatus {
    Pass,
    Warn,
    Fail,
    Skip,
    Info,
}

#[derive(Debug, Clone, Serialize)]
pub struct DiagnosticStep {
    pub id: &'static str,
    pub title: &'static str,
    pub status: StepStatus,
    pub detail: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum VerdictLevel {
    AppearsSuitable,
    NotSuitable,
    Inconclusive,
    Informational,
}

#[derive(Debug, Clone, Serialize)]
pub struct Verdict {
    pub level: VerdictLevel,
    pub summary: String,
    pub reasons: Vec<String>,
}

/// Answers to the nine questions, each kept separate on purpose.
#[derive(Debug, Clone, Serialize)]
pub struct MatchmakingAnswers {
    /// Q1 — provider estimate.
    pub public_ip: Option<PublicIpInfo>,
    /// Q2
    pub vpn_connected: Option<bool>,
    pub vpn_interface: Option<String>,
    /// Q3 — compares the estimate with the target country.
    pub exit_in_target_country: Option<bool>,
    /// Q4 — Valve-published POP list (CS2's in-game list is not readable).
    pub sdr_revision: Option<u64>,
    pub sdr_pops_with_relays: usize,
    pub target_country_has_pops: bool,
    /// Q5 — measured by this app with ICMP, not CS2's own SDR pings.
    pub pop_latencies: Vec<PopLatency>,
    /// Q6 — which interface relay traffic would use right now.
    pub relay_egress_interface: Option<String>,
    pub relay_usage_note: String,
    /// Q7
    pub game_server_location: String,
    /// Q8
    pub in_game_latency: String,
    /// Q9
    pub routed_through_target: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
pub struct MatchmakingReport {
    pub report_id: i64,
    pub profile: RegionProfile,
    pub vpn_profile: Option<VpnProfile>,
    pub target_country: Option<String>,
    pub generated_at: DateTime<Utc>,
    pub steps: Vec<DiagnosticStep>,
    pub answers: MatchmakingAnswers,
    pub dns_leak: Option<DnsLeakReport>,
    pub baseline: Vec<PingResponseLite>,
    pub verdict: Verdict,
    pub disclaimer: &'static str,
}

#[derive(Debug, Clone, Serialize)]
pub struct PingResponseLite {
    pub label: String,
    pub target: IpAddr,
    pub egress_interface: Option<String>,
    pub stats: LatencyStats,
}

#[derive(Debug, Clone, Serialize)]
pub struct QuickDiagnostics {
    pub report_id: i64,
    pub generated_at: DateTime<Utc>,
    pub results: Vec<PingResponseLite>,
    pub route_to_internet: Option<RouteLookup>,
}

#[derive(Debug, Clone, Serialize)]
pub struct MonitorSample {
    pub target: IpAddr,
    pub stats: LatencyStats,
    pub egress_interface: Option<String>,
    pub measured_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProgressEvent {
    pub run: &'static str,
    pub step: &'static str,
    pub status: StepStatus,
    pub detail: String,
}
