<script lang="ts">
  // Live latency from the backend monitor (`monitor:sample` events).
  import { app } from '$lib/stores/app.svelte';
  import { ms, pct, latencyHealth, relative } from '$lib/utils/format';
  import LatencyChart from './LatencyChart.svelte';
  import StatusBadge from './StatusBadge.svelte';
  import Metric from './Metric.svelte';

  const last = $derived(app.samples[app.samples.length - 1]);
  const points = $derived(
    app.samples.map((s) => ({ at: s.measured_at, avg: s.stats.avg_ms, loss: s.stats.packet_loss_pct, jitter: s.stats.jitter_ms }))
  );
</script>

<div class="monitor">
  <div class="grid cols-4">
    <Metric label="Latency (avg)" value={ms(last?.stats.avg_ms, 1)} sub={last ? `to ${last.target} via ${last.egress_interface ?? '?'}` : 'waiting for first sample'} />
    <Metric label="Jitter" value={ms(last?.stats.jitter_ms, 1)} sub="mean |Δ| between replies" />
    <Metric label="Packet loss" value={pct(last?.stats.packet_loss_pct)} sub={last ? `${last.stats.received}/${last.stats.sent} replies` : null} />
    <Metric label="Health" value={last ? '' : '—'} sub={last ? relative(last.measured_at) : null}>
      {#snippet extra()}{#if last}<StatusBadge level={latencyHealth(last.stats)} />{/if}{/snippet}
    </Metric>
  </div>
  <LatencyChart
    title="Latency to {app.settings?.monitor_target ?? 'monitor target'} (ms)"
    {points}
    emptyText={app.settings?.monitor_enabled === false ? 'The background monitor is disabled in Settings.' : 'Waiting for the first monitor sample…'}
  />
</div>

<style>
  .monitor { display: flex; flex-direction: column; gap: var(--space-4); }
</style>
