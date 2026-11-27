// Centralized application state. Components read from here; all data comes
// from backend commands or events — nothing is synthesized client-side.

import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { api, errorMessage } from '$lib/services/api';
import type { AppInfo, MonitorSample, PublicIpResult, Settings, SystemStatus } from '$lib/types/api';

const MAX_SAMPLES = 120;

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

  private unlisten: UnlistenFn | null = null;
  private started = false;

  async start() {
    if (this.started) return;
    this.started = true;
    this.unlisten = await listen<MonitorSample>('monitor:sample', (e) => {
      this.samples = [...this.samples, e.payload].slice(-MAX_SAMPLES);
    });
    await Promise.all([this.loadInfo(), this.loadSettings(), this.refreshStatus(), this.loadHistory()]);
    if (this.settings?.check_public_ip_on_startup) void this.refreshPublicIp(false);
  }

  stop() {
    this.unlisten?.();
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
