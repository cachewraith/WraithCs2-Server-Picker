// Centralized application state. Components read from here; all data comes
// from backend commands or events — nothing is synthesized client-side.

import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { api, errorMessage } from '$lib/services/api';
import type {
  AppInfo,
  AvailableUpdate,
  MonitorSample,
  PopLatency,
  PublicIpResult,
  Settings,
  SystemStatus,
  UpdateProgress,
  UpdateStatus,
  VpnProfileView
} from '$lib/types/api';

const MAX_SAMPLES = 120;

export type ReadinessId = 'tools' | 'polkit' | 'helper' | 'sdr' | 'vpn' | 'baseline';
export interface ReadinessItem {
  id: ReadinessId;
  label: string;
  ok: boolean;
  detail: string;
  optional: boolean;
}

class AppStore {
  info = $state<AppInfo | null>(null);
  infoError = $state<string | null>(null);
  settings = $state<Settings | null>(null);
  status = $state<SystemStatus | null>(null);
  statusError = $state<string | null>(null);
  statusLoading = $state(false);
  publicIp = $state<PublicIpResult | null>(null);
  publicIpError = $state<string | null>(null);
  publicIpLoading = $state(false);
  samples = $state<MonitorSample[]>([]);
  /** Most recent POP sweep (from any page), for the path strip. */
  sweep = $state<{ at: string; rows: PopLatency[] } | null>(null);
  vpnProfiles = $state<VpnProfileView[]>([]);
  sdrLoaded = $state(false);
  baselineDone = $state(false);

  updateStatus = $state<UpdateStatus | null>(null);
  updateAvailable = $state<AvailableUpdate | null>(null);
  updateProgress = $state<UpdateProgress | null>(null);

  paletteOpen = $state(false);

  private unlisteners: UnlistenFn[] = [];
  private started = false;

  readiness = $derived.by<ReadinessItem[]>(() => {
    const info = this.info;
    const helper = info?.helper;
    const missing = info?.dependencies.missing_required ?? [];
    return [
      {
        id: 'tools',
        label: 'System tools',
        ok: !!info && missing.length === 0,
        detail: !info ? 'checking…' : missing.length ? `missing: ${missing.join(', ')}` : `${info.dependencies.distro.name}`,
        optional: false
      },
      {
        id: 'polkit',
        label: 'Password prompts',
        ok: !!helper?.polkit_agent,
        detail: helper?.polkit_agent ? `polkit agent: ${helper.polkit_agent}` : 'no polkit agent running',
        optional: true
      },
      {
        id: 'helper',
        label: 'Privileged helper',
        ok: !!helper?.path && !helper.outdated,
        detail: !helper
          ? 'checking…'
          : helper.path && !helper.outdated
            ? `${helper.trusted ? 'installed' : 'development'} · v${helper.version ?? '?'}`
            : helper.can_install
              ? helper.outdated
                ? 'outdated, update available'
                : 'not installed, one click'
              : 'not installed',
        optional: true
      },
      {
        id: 'sdr',
        label: 'Valve relay data',
        ok: this.sdrLoaded,
        detail: this.sdrLoaded ? 'loaded' : 'not downloaded yet',
        optional: false
      },
      {
        id: 'vpn',
        label: 'VPN profile',
        ok: this.vpnProfiles.length > 0,
        detail: this.vpnProfiles.length ? `${this.vpnProfiles.length} imported` : 'none imported',
        optional: true
      },
      {
        id: 'baseline',
        label: 'Direct baseline',
        ok: this.baselineDone,
        detail: this.baselineDone ? 'measured' : 'not measured yet',
        optional: false
      }
    ];
  });

  async start() {
    if (this.started) return;
    this.started = true;
    this.unlisteners.push(
      await listen<MonitorSample>('monitor:sample', (e) => {
        this.samples = [...this.samples, e.payload].slice(-MAX_SAMPLES);
      }),
      await listen<AvailableUpdate>('update:available', (e) => {
        this.updateAvailable = e.payload;
      }),
      await listen<UpdateProgress>('update:progress', (e) => {
        this.updateProgress = e.payload;
      })
    );
    await Promise.all([this.loadInfo(), this.loadSettings(), this.refreshStatus(), this.loadContext()]);
    await this.loadHistory();
    if (this.settings?.check_public_ip_on_startup) void this.refreshPublicIp(false);
  }

  stop() {
    this.unlisteners.forEach((u) => u());
  }

  async loadInfo() {
    try {
      this.info = await api.appInfo();
      this.infoError = null;
    } catch (e) {
      this.infoError = errorMessage(e);
    }
  }

  async loadSettings() {
    try {
      this.settings = await api.settings();
    } catch (e) {
      this.infoError = errorMessage(e);
    }
  }

  async saveSettings(next: Settings) {
    this.settings = await api.updateSettings(next);
  }

  /** Data the readiness checklist needs. */
  async loadContext() {
    const [sdr, vpns, reports, profiles, upd] = await Promise.allSettled([
      api.sdrStatus(),
      api.vpnProfiles(),
      api.reports(200),
      api.regionProfiles(),
      api.updateStatus()
    ]);
    if (sdr.status === 'fulfilled') this.sdrLoaded = sdr.value.loaded;
    if (vpns.status === 'fulfilled') this.vpnProfiles = vpns.value;
    if (reports.status === 'fulfilled' && profiles.status === 'fulfilled') {
      const direct = profiles.value.find((p) => p.profile_type === 'direct')?.id;
      this.baselineDone = reports.value.some((r) => r.kind === 'matchmaking' && r.profile_id === direct);
    }
    if (upd.status === 'fulfilled') {
      this.updateStatus = upd.value;
      this.updateAvailable = upd.value.available;
    }
  }

  async refreshStatus() {
    this.statusLoading = true;
    try {
      this.status = await api.systemStatus();
      this.statusError = null;
    } catch (e) {
      this.statusError = errorMessage(e);
    } finally {
      this.statusLoading = false;
    }
  }

  async refreshPublicIp(force: boolean) {
    this.publicIpLoading = true;
    try {
      this.publicIp = await api.publicIp(force);
      this.publicIpError = null;
    } catch (e) {
      this.publicIpError = errorMessage(e);
    } finally {
      this.publicIpLoading = false;
    }
  }

  recordSweep(rows: PopLatency[]) {
    this.sweep = { at: new Date().toISOString(), rows };
  }

  /** Seed the chart with stored monitor measurements so it is not empty after restart. */
  async loadHistory() {
    try {
      const target = this.settings?.monitor_target ?? '1.1.1.1';
      const rows = await api.measurements(target, MAX_SAMPLES);
      this.samples = rows
        .filter((r) => r.target_type === 'monitor')
        .reverse()
        .map((r) => ({
          target: r.target,
          egress_interface: r.interface_name,
          measured_at: r.measured_at,
          stats: {
            sent: r.samples_sent,
            received: r.samples_received,
            packet_loss_pct: r.packet_loss,
            min_ms: r.min_ms,
            avg_ms: r.latency_ms,
            max_ms: r.max_ms,
            jitter_ms: r.jitter_ms
          }
        }));
    } catch {
      // History is optional; live samples will arrive.
    }
  }
}

export const app = new AppStore();
