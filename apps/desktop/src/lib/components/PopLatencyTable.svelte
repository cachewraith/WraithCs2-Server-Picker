<script lang="ts">
  // Measured ICMP latency per Valve POP with an inline magnitude bar.
  import type { PopLatency } from '$lib/types/api';
  import { ms, pct, latencyHealth } from '$lib/utils/format';
  import StatusBadge from './StatusBadge.svelte';
  let { rows, showDistance = false, limit = 0 }: { rows: PopLatency[]; showDistance?: boolean; limit?: number } = $props();
  let showAll = $state(false);
  const shown = $derived(limit > 0 && !showAll ? rows.slice(0, limit) : rows);
  const max = $derived(Math.max(1, ...rows.map((r) => r.stats.avg_ms ?? 0)));
  const hl: Record<string, string> = { good: 'Good', warning: 'Fair', serious: 'Poor', critical: 'No reply', unknown: '—' };
</script>

<div class="scroll-x">
  <table>
    <thead>
      <tr>
        <th>POP</th><th>Location</th><th class="r">Avg</th><th>Latency</th><th class="r">Jitter</th><th class="r">Loss</th>
        {#if showDistance}<th class="r">From target</th>{/if}
        <th>Via</th><th></th>
      </tr>
    </thead>
    <tbody>
      {#each shown as r (r.code)}
        <tr class="hover">
          <td class="mono">{r.code}</td>
          <td><span class="loc">{r.description ?? 'Unknown'}</span><span class="mono muted small"> {r.relay}</span></td>
          <td class="r">{ms(r.stats.avg_ms)}</td>
          <td class="barcell" title={ms(r.stats.avg_ms, 1)}>
            {#if r.stats.avg_ms !== null}<span class="bar" style="width:{((r.stats.avg_ms / max) * 100).toFixed(1)}%"></span>{/if}
          </td>
          <td class="r">{ms(r.stats.jitter_ms, 1)}</td>
          <td class="r">{pct(r.stats.packet_loss_pct)}</td>
          {#if showDistance}<td class="r">{r.distance_to_target_km !== null ? `${r.distance_to_target_km.toLocaleString()} km` : '—'}</td>{/if}
          <td class="mono small muted">{r.egress_interface ?? '?'}</td>
          <td><StatusBadge level={latencyHealth(r.stats)} label={hl[latencyHealth(r.stats)]} quiet /></td>
        </tr>
      {/each}
    </tbody>
  </table>
</div>
<div class="spread foot">
  <p class="muted small">ICMP echo to one published relay per POP, measured by this app. CS2 uses its own relay pings; values can differ.</p>
  {#if limit > 0 && rows.length > limit}<button class="ghost sm" onclick={() => (showAll = !showAll)}>{showAll ? 'Show fewer' : `Show all ${rows.length}`}</button>{/if}
</div>

<style>
  .loc { color: var(--ink-1); }
  .barcell { width: 20%; min-width: 110px; }
  .bar { display: block; height: 6px; background: var(--accent); border-radius: 0 3px 3px 0; min-width: 2px; }
  .foot { margin-top: 10px; }
</style>
