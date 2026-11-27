// Typed wrappers around Tauri commands. The only place the frontend talks to
// the backend. Top-level argument names are camelCase (Tauri converts them to
// the Rust snake_case parameter names); struct payloads keep snake_case fields.

import { invoke } from '@tauri-apps/api/core';
import type * as T from '$lib/types/api';

export function isAppError(e: unknown): e is T.AppError {
  return typeof e === 'object' && e !== null && 'kind' in e && 'message' in e;
}

export function errorMessage(e: unknown): string {
  if (isAppError(e)) return e.message;
  if (e instanceof Error) return e.message;
  return String(e);
}

const call = <R>(cmd: string, args?: Record<string, unknown>) => invoke<R>(cmd, args);

export const api = {
  // system
  appInfo: () => call<T.AppInfo>('get_app_info'),
  systemStatus: () => call<T.SystemStatus>('get_system_status'),
  publicIp: (force: boolean) => call<T.PublicIpResult>('get_public_ip', { force }),

  // diagnostics
  ping: (target: string, targetType: string, count?: number) =>
    call<T.PingResponse>('run_ping', { target, targetType, count: count ?? null }),
  traceroute: (target: string) => call<T.Hop[]>('run_traceroute', { target }),
  mtr: (target: string) => call<T.MtrHop[]>('run_mtr', { target }),
  dnsLookup: (host: string) => call<T.DnsLookupResult>('dns_lookup', { host }),
  routes: () => call<T.RouteOverview>('get_routes'),
  routeLookup: (target: string) => call<T.RouteLookup>('route_lookup', { target }),
  interfaces: () => call<T.NetInterface[]>('get_interfaces'),
  pingPops: (codes?: string[]) => call<T.PopLatency[]>('ping_pops', { codes: codes ?? null }),
  quickDiagnostics: () => call<T.QuickDiagnostics>('run_quick_diagnostics'),
  measurements: (target?: string, limit?: number) =>
    call<T.Measurement[]>('get_measurements', { target: target ?? null, limit: limit ?? null }),
  latestReport: (kind?: string) => call<T.DiagnosticReportRow | null>('get_latest_report', { kind: kind ?? null }),
  reports: (limit?: number) => call<T.DiagnosticReportRow[]>('list_reports', { limit: limit ?? null }),

  // SDR / regions
  sdrStatus: () => call<T.SdrStatus>('get_sdr_status'),
  refreshSdr: () => call<T.SdrStatus>('refresh_sdr'),
  regions: () => call<T.RegionsView>('get_regions'),
  sdrSnapshots: () => call<T.SnapshotRow[]>('list_sdr_snapshots'),

  // VPN
  vpnProfiles: () => call<T.VpnProfileView[]>('list_vpn_profiles'),
  importVpn: (request: T.ImportVpnRequest) => call<T.VpnProfileView>('import_vpn_profile', { request }),
  updateVpn: (id: number, update: T.VpnProfileUpdate) => call<T.VpnProfile>('update_vpn_profile', { id, update }),
  deleteVpn: (id: number, deleteFile: boolean) => call<void>('delete_vpn_profile', { id, deleteFile }),
  previewConnect: (id: number) => call<T.ConnectPreview>('preview_vpn_connect', { id }),
  connectVpn: (id: number) => call<T.ConnectResult>('connect_vpn', { id, approved: true }),
  disconnectVpn: (id: number) => call<string>('disconnect_vpn', { id, approved: true }),
  verifyVpn: (id: number) => call<T.VpnVerification>('verify_vpn', { id }),
  vpnPeerStatus: (id: number) => call<T.WgStatus>('vpn_peer_status', { id }),

  // firewall
  firewallPreview: (request: T.FirewallRequest) => call<T.FirewallPreview>('firewall_preview', { request }),
  firewallApply: (request: T.FirewallRequest, approvedSha256: string) =>
    call<T.FirewallApplyResult>('firewall_apply', { request, approvedSha256 }),
  firewallInspect: () => call<T.FirewallInspectView>('firewall_inspect'),
  firewallRemove: () => call<T.FirewallApplyResult>('firewall_remove', { approved: true }),
  firewallRollback: () => call<T.FirewallApplyResult>('firewall_rollback', { approved: true }),
  firewallHistory: () => call<T.FirewallChange[]>('firewall_history'),

  // matchmaking
  regionProfiles: () => call<T.RegionProfile[]>('list_region_profiles'),
  updateRegionProfile: (id: number, update: T.RegionProfileUpdate) =>
    call<T.RegionProfile>('update_region_profile', { id, update }),
  runMatchmaking: (profileId: number) => call<T.MatchmakingReport>('run_matchmaking_diagnostics', { profileId }),
  recordSession: (session: T.NewMatchSession) => call<T.MatchSession>('record_match_session', { session }),
  sessions: () => call<T.MatchSession[]>('list_match_sessions'),
  deleteSession: (id: number) => call<void>('delete_match_session', { id }),

  // updates, helper, uninstall
  updateStatus: () => call<T.UpdateStatus>('get_update_status'),
  checkUpdate: () => call<T.AvailableUpdate | null>('check_for_update'),
  installUpdate: () => call<string>('install_update', { approved: true }),
  restartApp: () => call<void>('restart_app'),
  installHelper: () => call<T.HelperInfo>('install_helper', { approved: true }),
  uninstallPlan: () => call<T.UninstallPlan>('get_uninstall_plan'),
  uninstallApp: (removeData: boolean) => call<void>('uninstall_app', { approved: true, removeData }),

  // settings
  settings: () => call<T.Settings>('get_settings'),
  updateSettings: (settings: T.Settings) => call<T.Settings>('update_settings', { settings })
};
