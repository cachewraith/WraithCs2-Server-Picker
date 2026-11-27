<script lang="ts">
  // Measured ICMP latency per Valve POP, with an inline magnitude bar
  // (single hue; value labelled in text, never by color alone).
  import type { PopLatency } from '$lib/types/api';
  import { ms, pct, latencyHealth } from '$lib/utils/format';
  import StatusBadge from './StatusBadge.svelte';
  let { rows, showDistance = false, limit = 0 }: { rows: PopLatency[]; showDistance?: boolean; limit?: number } = $props();
  const shown = $derived(limit > 0 ? rows.slice(0, limit) : rows);
  const max = $derived(Math.max(1, ...rows.map((r) => r.stats.avg_ms ?? 0)));
</script>

<div class="scroll-x">
  <table>
    <thead>
      <tr>
        <th>POP</th><th>Location (Valve)</th><th>Relay</th><th>Via</th>
        <th class="num">Avg</th><th>Latency</th><th class="num">Jitter</th><th class="num">Loss</th>
        {#if showDistance}<th class="num">Distance to target</th>{/if}
        <th>Status</th>
      </tr>
    </thead>
    <tbody>
      {#each shown as r (r.code)}
        <tr>
          <td class="mono">{r.code}</td>
          <td>{r.description ?? 'Unknown'}</td>
          <td class="mono small">{r.relay}</td>
          <td class="mono small">{r.egress_interface ?? '?'}</td>
          <td class="num">{ms(r.stats.avg_ms)}</td>
          <td class="barcell" title={ms(r.stats.avg_ms, 1)}>
            {#if r.stats.avg_ms !== null}<span class="bar" style="width:{((r.stats.avg_ms / max) * 100).toFixed(1)}%"></span>{/if}
          </td>
          <td class="num">{ms(r.stats.jitter_ms, 1)}</td>
          <td class="num">{pct(r.stats.packet_loss_pct)}</td>
          {#if showDistance}<td class="num">{r.distance_to_target_km !== null ? `${r.distance_to_target_km.toLocaleString()} km` : '—'}</td>{/if}
          <td><StatusBadge level={latencyHealth(r.stats)} /></td>
        </tr>
      {/each}
    </tbody>
  </table>
</div>
<p class="muted small">ICMP echo to one published relay per POP, measured by this app. CS2 uses its own SDR pings; values can differ.</p>

<style>
  .barcell { width: 22%; min-width: 120px; vertical-align: middle; }
  .bar { display: block; height: 8px; background: var(--accent); border-radius: 0 4px 4px 0; }
  p { margin-top: 6px; }
</style>
