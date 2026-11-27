// Pure formatting helpers. No business logic.

import type { Confidence, LatencyStats } from '$lib/types/api';

export function ms(v: number | null | undefined, digits = 0): string {
  return v === null || v === undefined || !Number.isFinite(v) ? '—' : `${v.toFixed(digits)} ms`;
}

export function pct(v: number | null | undefined, digits = 0): string {
  return v === null || v === undefined || !Number.isFinite(v) ? '—' : `${v.toFixed(digits)} %`;
}

export function bytes(v: number | null | undefined): string {
  if (v === null || v === undefined) return '—';
  const units = ['B', 'KiB', 'MiB', 'GiB', 'TiB'];
  let n = v;
  let i = 0;
  while (n >= 1024 && i < units.length - 1) {
    n /= 1024;
    i++;
  }
  return `${n.toFixed(i === 0 ? 0 : 1)} ${units[i]}`;
}

export function dateTime(iso: string | null | undefined): string {
  if (!iso) return '—';
  const d = new Date(iso);
  return Number.isNaN(d.getTime()) ? '—' : d.toLocaleString();
}

export function timeOnly(iso: string): string {
  const d = new Date(iso);
  return d.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit', second: '2-digit' });
}

export function relative(iso: string | null | undefined): string {
  if (!iso) return 'never';
  const diff = (Date.now() - new Date(iso).getTime()) / 1000;
  if (!Number.isFinite(diff)) return '—';
  if (diff < 60) return 'just now';
  if (diff < 3600) return `${Math.round(diff / 60)} min ago`;
  if (diff < 86400) return `${Math.round(diff / 3600)} h ago`;
  return `${Math.round(diff / 86400)} d ago`;
}

export const confidenceLabel: Record<Confidence, string> = {
  verified: 'Verified',
  sourced: 'Sourced (Valve)',
  parsed: 'Parsed from Valve text',
  estimated: 'Estimate',
  unknown: 'Unknown'
};

export type Health = 'good' | 'warning' | 'serious' | 'critical' | 'unknown';

/** Classify a latency measurement for status display (always shown with a label). */
export function latencyHealth(s: LatencyStats | null | undefined): Health {
  if (!s || s.avg_ms === null) return s && s.sent > 0 ? 'critical' : 'unknown';
  if (s.packet_loss_pct >= 20) return 'critical';
  if (s.packet_loss_pct > 2 || s.avg_ms > 150) return 'serious';
  if (s.avg_ms > 80 || (s.jitter_ms ?? 0) > 15) return 'warning';
  return 'good';
}

export function countryFlagless(code: string | null | undefined, name?: string | null): string {
  if (!code) return 'Unknown';
  return name ? `${name} (${code})` : code;
}
