<script lang="ts">
  // Live latency from the backend monitor (`monitor:sample` events).
  import { app } from '$lib/stores/app.svelte';
  import { latencyHealth, relative } from '$lib/utils/format';
  import LatencyChart from './LatencyChart.svelte';
  import StatusBadge from './StatusBadge.svelte';
  import Readout from './Readout.svelte';

  const last = $derived(app.samples[app.samples.length - 1]);
  const fmt = (v: number | null | undefined, d = 1) => (v === null || v === undefined ? '—' : v.toFixed(d));
  const points = $derived(app.samples.map((s) => ({ at: s.measured_at, avg: s.stats.avg_ms, loss: s.stats.packet_loss_pct, jitter: s.stats.jitter_ms })));
  const healthLabel: Record<string, string> = { good: 'Healthy', warning: 'Elevated', serious: 'Degraded', critical: 'Failing', unknown: 'Waiting' };
</script>

<div class="mon">
  <div class="readouts">
    <Readout size="lg" label="Latency" value={fmt(last?.stats.avg_ms)} unit="ms" sub={last ? `to ${last.target} via ${last.egress_interface ?? '?'}` : 'waiting for first sample'} />
    <Readout size="lg" label="Jitter" value={fmt(last?.stats.jitter_ms)} unit="ms" sub="mean change between replies" />
    <Readout size="lg" label="Packet loss" value={fmt(last?.stats.packet_loss_pct, 0)} unit="%" sub={last ? `${last.stats.received} of ${last.stats.sent} replies` : null} />
    <div class="health">
      <span class="lbl">Link</span>
      {#if last}<StatusBadge level={latencyHealth(last.stats)} label={healthLabel[latencyHealth(last.stats)]} />{:else}<span class="muted">—</span>{/if}
      <span class="muted small">{last ? `sampled ${relative(last.measured_at)} · every ${app.settings?.monitor_interval_secs ?? '?'} s` : ''}</span>
    </div>
  </div>
  <LatencyChart
    title="Round-trip time to {app.settings?.monitor_target ?? 'monitor target'}, ms"
    {points}
    height={180}
    emptyText={app.settings?.monitor_enabled === false ? 'The latency monitor is off. Turn it on in Settings.' : 'Waiting for the first sample…'}
  />
</div>

<style>
  .mon { display: flex; flex-direction: column; gap: var(--s5); }
  .readouts { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)) minmax(180px, 0.8fr); gap: var(--s5); }
  .readouts > :global(*:not(:first-child)) { border-left: 1px solid var(--line); padding-left: var(--s5); }
  .health { display: flex; flex-direction: column; gap: 8px; }
  .lbl { font-size: 12px; color: var(--ink-3); }
</style>
