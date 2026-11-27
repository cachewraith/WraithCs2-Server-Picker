<script lang="ts">
  import type { PopView } from '$lib/types/api';
  import ConfidenceBadge from './ConfidenceBadge.svelte';
  import { dateTime } from '$lib/utils/format';
  let { pop, latency = null }: { pop: PopView; latency?: number | null } = $props();
  let open = $state(false);
  const place = $derived([pop.city, pop.region, pop.country_name].filter(Boolean).join(', ') || 'Unknown');
</script>

<article class="card">
  <div class="spread">
    <div class="row">
      <span class="code mono">{pop.code}</span>
      {#if pop.aliases.length}<span class="muted small">alias {pop.aliases.join(', ')}</span>{/if}
    </div>
    <ConfidenceBadge value={pop.location_confidence} title="Location parsed from Valve's description text" />
  </div>
  <div class="desc">{pop.description ?? 'No description'}</div>
  <div class="secondary small">{place}{pop.provider ? ` · hosted by ${pop.provider}` : ''}{pop.site ? ` · ${pop.site}` : ''}</div>
  <div class="row small meta">
    <span>{pop.relays.length} relay{pop.relays.length === 1 ? '' : 's'}</span>
    {#if pop.tier !== null}<span class="muted">tier {pop.tier}</span>{/if}
    {#if latency !== null && latency !== undefined}<span>measured {latency.toFixed(0)} ms</span>{/if}
  </div>
  {#if pop.relays.length}
    <button class="ghost small toggle" onclick={() => (open = !open)} aria-expanded={open}>{open ? 'Hide' : 'Show'} relay addresses</button>
    {#if open}
      <table class="mono small">
        <thead><tr><th>Address (CIDR)</th><th>UDP ports</th></tr></thead>
        <tbody>
          {#each pop.relays as r}
            <tr><td>{r.cidr}</td><td>{r.port_min ?? '?'}–{r.port_max ?? '?'}</td></tr>
          {/each}
        </tbody>
      </table>
      <div class="muted small">Source: Valve GetSDRConfig · {dateTime(pop.last_updated)}</div>
    {/if}
  {:else}
    <div class="muted small">Valve publishes no relay addresses for this POP.</div>
  {/if}
</article>

<style>
  .card {
    background: var(--surface-1); border: 1px solid var(--border); border-radius: 8px;
    padding: var(--space-3) var(--space-4); display: flex; flex-direction: column; gap: 6px; min-width: 0;
  }
  .code { font-weight: 600; font-size: 14px; color: var(--text-1); }
  .desc { font-weight: 500; }
  .meta { color: var(--text-2); gap: 12px; }
  .toggle { align-self: flex-start; padding: 0; min-height: 22px; color: var(--accent); }
  table td, table th { padding: 3px 6px; }
</style>
