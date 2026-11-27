// Types mirroring the Rust DTOs (apps/desktop/src-tauri/src/models and the
// domain crates). Keep in sync with the backend. IPs and timestamps are strings.

export type Ip = string;
export type IsoTime = string;

export type Confidence = 'verified' | 'sourced' | 'parsed' | 'estimated' | 'unknown';

export interface AppError {
  kind: 'invalid' | 'not_found' | 'unavailable' | 'conflict' | 'privileged' | 'internal';
  message: string;
}

export interface LatencyStats {
  sent: number;
  received: number;
  packet_loss_pct: number;
  min_ms: number | null;
  avg_ms: number | null;
  max_ms: number | null;
  jitter_ms: number | null;
}

export interface AppPaths {
  config_dir: string;
  data_dir: string;
  cache_dir: string;
}

export interface HelperInfo {
  path: string | null;
  trusted: boolean;
  development: boolean;
  version: string | null;
  outdated: boolean;
  version_mismatch: boolean;
  can_install: boolean;
  pkexec_available: boolean;
  polkit_agent: string | null;
  polkit_agent_hint: string | null;
  problem: string | null;
}

export interface Distro {
  family: 'arch' | 'debian' | 'fedora' | 'other';
  name: string;
  id: string;
  version_id: string | null;
}

export interface ToolStatus {
  tool: string;
  binary: string;
  package: string;
  required: boolean;
  installed: boolean;
  purpose: string;
}

export interface DependencyReport {
  distro: Distro;
  tools: ToolStatus[];
  polkit_agent: string | null;
  polkit_agent_hint: string | null;
  missing_required: string[];
  install_command: string | null;
}

export interface AppInfo {
  version: string;
  paths: AppPaths;
  helper: HelperInfo;
  dependencies: DependencyReport;
  userns_available: boolean;
  settings_warning: string | null;
}

export interface InterfaceAddress {
  address: Ip;
  prefix_len: number;
  scope: string;
}

export type InterfaceKind = 'loopback' | 'ethernet' | 'wireless' | 'wire_guard' | 'tunnel' | 'bridge' | 'virtual' | 'other';

export interface NetInterface {
  name: string;
  kind: InterfaceKind;
  operstate: string;
  up: boolean;
  lower_up: boolean;
  mtu: number | null;
  addresses: InterfaceAddress[];
}

export interface Route {
  destination: string;
  gateway: Ip | null;
  device: string | null;
  protocol: string | null;
  metric: number | null;
  preferred_source: Ip | null;
  table: string | null;
}

export interface RouteLookup {
  destination: Ip;
  device: string | null;
  gateway: Ip | null;
  source: Ip | null;
}

export interface Rule {
  priority: number | null;
  summary: string;
}

export interface RouteOverview {
  default_routes: Route[];
  main_table: Route[];
  rules: Rule[];
}

export interface DnsServer {
  address: Ip;
  link: string | null;
}

export interface DnsConfig {
  source: 'systemd_resolved' | 'resolv_conf';
  servers: DnsServer[];
  search: string[];
  uses_resolved_stub: boolean;
}

export interface WireGuardInterface {
  name: string;
  up: boolean;
  addresses: InterfaceAddress[];
  profile_id: number | null;
}

export interface GameProcesses {
  steam_pids: number[];
  cs2_pids: number[];
}

export interface SystemStatus {
  interfaces: NetInterface[];
  default_routes: Route[];
  internet_interface: string | null;
  internet_gateway: Ip | null;
  wireguard: WireGuardInterface[];
  vpn_full_tunnel: string | null;
  processes: GameProcesses;
  dns: DnsConfig;
  collected_at: IsoTime;
}

export interface PublicIpInfo {
  ip: Ip;
  country_code: string | null;
  country_name: string | null;
  city: string | null;
  isp: string | null;
  asn: string | null;
  provider: string;
  confidence: Confidence;
}

export interface PublicIpResult {
  info: PublicIpInfo;
  fetched_at: IsoTime;
  cached: boolean;
}

export interface PingResult {
  target: Ip;
  samples_ms: number[];
  stats: LatencyStats;
}

export interface PingResponse {
  input: string;
  resolved: Ip;
  target_type: string;
  pop_code: string | null;
  egress_interface: string | null;
  result: PingResult;
  measurement_id: number;
}

export interface Hop {
  ttl: number;
  address: Ip | null;
  rtts_ms: number[];
}

export interface MtrHop {
  hop: number;
  host: string | null;
  loss_pct: number;
  sent: number;
  last_ms: number;
  avg_ms: number;
  best_ms: number;
  worst_ms: number;
  stdev_ms: number;
}

export interface DnsLookupResult {
  host: string;
  addresses: Ip[];
  dns: DnsConfig;
}

export interface PopLatency {
  code: string;
  description: string | null;
  country_code: string | null;
  relay: Ip;
  egress_interface: string | null;
  stats: LatencyStats;
  distance_to_target_km: number | null;
}

export interface PingResponseLite {
  label: string;
  target: Ip;
  egress_interface: string | null;
  stats: LatencyStats;
}

export interface QuickDiagnostics {
  report_id: number;
  generated_at: IsoTime;
  results: PingResponseLite[];
  route_to_internet: RouteLookup | null;
}

export interface Measurement {
  id: number;
  target: string;
  target_type: string;
  pop_code: string | null;
  latency_ms: number | null;
  min_ms: number | null;
  max_ms: number | null;
  jitter_ms: number | null;
  packet_loss: number;
  samples_sent: number;
  samples_received: number;
  method: string;
  interface_name: string | null;
  vpn_profile_id: number | null;
  measured_at: IsoTime;
}

export interface DiagnosticReportRow {
  id: number;
  kind: string;
  profile_id: number | null;
  verdict: string | null;
  report_json: string;
  created_at: IsoTime;
}

export interface MonitorSample {
  target: Ip;
  stats: LatencyStats;
  egress_interface: string | null;
  measured_at: IsoTime;
}

export interface SdrDiff {
  old_revision: number | null;
  new_revision: number | null;
  added_pops: string[];
  removed_pops: string[];
  changed_pops: string[];
}

export interface SdrStatus {
  loaded: boolean;
  from_cache: boolean;
  revision: number | null;
  fetched_at: IsoTime | null;
  sha256: string | null;
  source_url: string | null;
  pop_count: number;
  relay_count: number;
  pops_with_relays: number;
  warnings: string[];
  unknown_top_level: string[];
  last_error: string | null;
  last_diff: SdrDiff | null;
}

export interface RelayView {
  address: Ip;
  cidr: string;
  port_min: number | null;
  port_max: number | null;
}

export interface PopView {
  code: string;
  description: string | null;
  aliases: string[];
  country_code: string | null;
  country_name: string | null;
  region: string | null;
  city: string | null;
  site: string | null;
  provider: string | null;
  location_confidence: Confidence;
  latitude: number | null;
  longitude: number | null;
  tier: number | null;
  partners: number | null;
  relays: RelayView[];
  source: string;
  last_updated: IsoTime;
}

export interface NearPop {
  code: string;
  description: string | null;
  country_code: string | null;
  distance_km: number;
  min_fibre_rtt_ms: number;
  reference_city: string;
}

export interface TargetRegionView {
  id: string;
  name: string;
  country_code: string;
  pops_in_country: string[];
  nearest: NearPop[];
  note: string;
}

export interface RegionsView {
  sdr: SdrStatus;
  pops: PopView[];
  targets: TargetRegionView[];
}

export interface SnapshotRow {
  id: number;
  revision: number | null;
  sha256: string;
  source_url: string;
  fetched_at: IsoTime;
  pop_count: number;
  relay_count: number;
  changes_json: string;
}

export interface VpnProfile {
  id: number;
  name: string;
  provider: string | null;
  endpoint: string | null;
  interface_name: string;
  config_path: string;
  expected_country: string | null;
  notes: string | null;
  last_exit_ip: string | null;
  last_exit_country: string | null;
  last_connected_at: IsoTime | null;
  created_at: IsoTime;
  updated_at: IsoTime;
}

export interface WgPeerSummary {
  public_key: string | null;
  endpoint: string | null;
  endpoint_host: string | null;
  endpoint_port: number | null;
  allowed_ips: string[];
  has_preshared_key: boolean;
  persistent_keepalive: number | null;
}

export interface WgConfigSummary {
  has_private_key: boolean;
  private_key_well_formed: boolean;
  addresses: string[];
  dns_servers: Ip[];
  dns_search: string[];
  mtu: number | null;
  listen_port: number | null;
  table: string | null;
  hooks: string[];
  peers: WgPeerSummary[];
  full_tunnel_v4: boolean;
  full_tunnel_v6: boolean;
  warnings: string[];
  errors: string[];
}

export interface VpnRuntime {
  interface_exists: boolean;
  up: boolean;
  addresses: InterfaceAddress[];
  carries_internet: boolean;
}

export interface VpnProfileView {
  profile: VpnProfile;
  summary: WgConfigSummary | null;
  config_error: string | null;
  runtime: VpnRuntime;
}

export interface ImportVpnRequest {
  source_path: string;
  name: string;
  interface_name: string;
  provider: string | null;
  expected_country: string | null;
  notes: string | null;
}

export interface VpnProfileUpdate {
  name: string;
  provider: string | null;
  expected_country: string | null;
  notes: string | null;
}

export interface ConnectPreview {
  profile_id: number;
  interface: string;
  endpoint: string | null;
  changes_default_route: boolean;
  changes_dns: boolean;
  dns_servers: Ip[];
  allowed_ips: string[];
  blockers: string[];
  warnings: string[];
  helper: HelperInfo;
}

export interface VpnVerification {
  interface_up: boolean;
  internet_interface: string | null;
  routed_through_vpn: boolean;
  public_ip: PublicIpResult | null;
  public_ip_error: string | null;
  exit_country_matches_expected: boolean | null;
  connectivity: LatencyStats | null;
}

export interface ConnectResult {
  log: string;
  verification: VpnVerification;
}

export interface WgPeerStatus {
  public_key: string;
  endpoint: string | null;
  latest_handshake: number | null;
  rx_bytes: number;
  tx_bytes: number;
}

export interface WgStatus {
  interface: string;
  public_key: string | null;
  listen_port: number | null;
  peers: WgPeerStatus[];
}

export interface FirewallRequest {
  observe_pops: string[];
  block_pops: string[];
}

export interface FirewallPlan {
  observe: Ip[];
  block: Ip[];
}

export interface SyntaxCheck {
  performed: boolean;
  ok: boolean;
  method: string;
  message: string | null;
}

export interface FirewallPreview {
  plan: FirewallPlan;
  script: string;
  script_sha256: string;
  observe_count: number;
  block_count: number;
  observe_pops: string[];
  block_pops: string[];
  protected: Ip[];
  syntax_check: SyntaxCheck;
  dry_run: boolean;
  warnings: string[];
}

export interface ElementCounter {
  address: Ip;
  packets: number | null;
  bytes: number | null;
}

export interface RuleSummary {
  chain: string;
  handle: number | null;
  comment: string | null;
  verdict: string | null;
  packets: number | null;
  bytes: number | null;
}

export interface AppTableState {
  present: boolean;
  observe: ElementCounter[];
  block: ElementCounter[];
  rules: RuleSummary[];
  unrecognized: string[];
}

export interface ObservedRelay {
  address: Ip;
  pop_code: string | null;
  packets: number | null;
  bytes: number | null;
  blocked: boolean;
}

export interface FirewallInspectView {
  tables: [string, string][];
  app_table: AppTableState;
  relays: ObservedRelay[];
  inspected_at: IsoTime;
}

export interface FirewallApplyResult {
  dry_run: boolean;
  change_id: number;
  script: string;
  message: string;
}

export interface FirewallChange {
  id: number;
  action: string;
  plan_json: string;
  previous_plan_json: string | null;
  script: string;
  status: 'applied' | 'failed' | 'dry_run';
  message: string | null;
  created_at: IsoTime;
}

export type ProfileType = 'direct' | 'russia_vpn' | 'custom_vpn' | 'diagnostic';

export interface RegionProfile {
  id: number;
  name: string;
  country_code: string | null;
  city: string | null;
  profile_type: ProfileType;
  vpn_profile_id: number | null;
  blocked_pops: string;
  notes: string | null;
  created_at: IsoTime;
  updated_at: IsoTime;
}

export interface RegionProfileUpdate {
  country_code: string | null;
  vpn_profile_id: number | null;
  blocked_pops: string[];
  notes: string | null;
}

export type StepStatus = 'pass' | 'warn' | 'fail' | 'skip' | 'info';

export interface DiagnosticStep {
  id: string;
  title: string;
  status: StepStatus;
  detail: string;
}

export type VerdictLevel = 'appears_suitable' | 'not_suitable' | 'inconclusive' | 'informational';

export interface Verdict {
  level: VerdictLevel;
  summary: string;
  reasons: string[];
}

export interface DnsServerPath {
  server: Ip;
  egress_device: string | null;
  via_vpn: boolean;
  local_stub: boolean;
}

export interface DnsLeakReport {
  vpn_interface: string | null;
  servers: DnsServerPath[];
  verdict: 'no_leak_detected' | 'leak_likely' | 'not_applicable';
  explanation: string;
}

export interface MatchmakingAnswers {
  public_ip: PublicIpInfo | null;
  vpn_connected: boolean | null;
  vpn_interface: string | null;
  exit_in_target_country: boolean | null;
  sdr_revision: number | null;
  sdr_pops_with_relays: number;
  target_country_has_pops: boolean;
  pop_latencies: PopLatency[];
  relay_egress_interface: string | null;
  relay_usage_note: string;
  game_server_location: string;
  in_game_latency: string;
  routed_through_target: boolean | null;
}

export interface MatchmakingReport {
  report_id: number;
  profile: RegionProfile;
  vpn_profile: VpnProfile | null;
  target_country: string | null;
  generated_at: IsoTime;
  steps: DiagnosticStep[];
  answers: MatchmakingAnswers;
  dns_leak: DnsLeakReport | null;
  baseline: PingResponseLite[];
  verdict: Verdict;
  disclaimer: string;
}

export interface ProgressEvent {
  run: string;
  step: string;
  status: StepStatus;
  detail: string;
}

export type MatchMode = 'premier' | 'competitive' | 'wingman' | 'casual' | 'deathmatch' | 'other';
export type MatchResult = 'russian_server' | 'other_server' | 'unknown' | 'failed_to_queue';

export interface MatchSession {
  id: number;
  mode: MatchMode;
  vpn_profile_id: number | null;
  public_ip_country: string | null;
  server_country: string | null;
  server_location: string | null;
  server_ip: string | null;
  relay_pop: string | null;
  ping_ms: number | null;
  packet_loss: number | null;
  result: MatchResult;
  notes: string | null;
  played_at: IsoTime;
  created_at: IsoTime;
}

export interface NewMatchSession {
  mode: MatchMode;
  vpn_profile_id: number | null;
  public_ip_country: string | null;
  server_country: string | null;
  server_location: string | null;
  server_ip: string | null;
  relay_pop: string | null;
  ping_ms: number | null;
  packet_loss: number | null;
  result: MatchResult;
  notes: string | null;
  played_at: IsoTime;
}

export type GeoProvider = 'ipinfo' | 'ifconfig_co' | 'ipapi_co';

export interface Settings {
  geolocation_provider: GeoProvider;
  check_public_ip_on_startup: boolean;
  monitor_enabled: boolean;
  monitor_interval_secs: number;
  monitor_target: string;
  ping_count: number;
  firewall_dry_run: boolean;
  target_country: string;
  active_profile_id: number | null;
  sdr_refresh_hours: number;
  check_updates_on_startup: boolean;
}

export type InstallKind = 'app_image' | 'deb' | 'rpm' | 'development' | 'unknown';

export interface AvailableUpdate {
  version: string;
  current_version: string;
  date: string | null;
  notes: string | null;
}

export interface UpdateStatus {
  current_version: string;
  install_kind: InstallKind;
  install_label: string;
  can_self_update: boolean;
  reason: string | null;
  last_checked: IsoTime | null;
  available: AvailableUpdate | null;
  release_page: string;
}

export interface UpdateProgress {
  downloaded: number;
  total: number | null;
  finished: boolean;
}

export interface UninstallPlan {
  install_kind: InstallKind;
  supported: boolean;
  package: string | null;
  appimage_path: string | null;
  removes_local_helper: boolean;
  commands: string[];
  data_dirs: string[];
  note: string | null;
}
