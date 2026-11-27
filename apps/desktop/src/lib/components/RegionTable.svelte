<script lang="ts">
  // Valve POPs as an expandable list (replaces the card grid).
  import type { PopLatency, PopView } from '$lib/types/api';
  import ConfidenceBadge from './ConfidenceBadge.svelte';
  import Icon from './Icon.svelte';
  import { dateTime, ms } from '$lib/utils/format';
  let { pops, latencies = [] }: { pops: PopView[]; latencies?: PopLatency[] } = $props();
  let open = $state<string | null>(null);
  const lat = (code: string) => latencies.find((l) => l.code === code)?.stats.avg_ms ?? null;
  const place = (p: PopView) => [p.city, p.region].filter(Boolean).join(', ') || '—';
</script>

<table>
  <thead>
    <tr><th></th><th>POP</th><th>Location</th><th>Country</th><th>Hosted by</th><th class="r">Relays</th><th class="r">Measured</th><th>Data</th></tr>
  </thead>
  <tbody>
    {#each pops as p (p.code)}
      <tr class="hover poprow" onclick={() => (open = open === p.code ? null : p.code)}>
        <td class="tw"><button class="ghost sm exp" class:o={open === p.code} aria-expanded={open === p.code} aria-label="Details for {p.code}"><Icon name="chevron" size={13} /></button></td>
        <td class="mono code">{p.code}{#if p.aliases.length}<span class="muted small"> / {p.aliases.join(', ')}</span>{/if}</td>
        <td>{place(p)}{#if p.site}<span class="muted"> · {p.site}</span>{/if}</td>
        <td>{p.country_name ?? 'Unknown'}</td>
        <td class="dim">{p.provider ?? 'Valve'}</td>
        <td class="r">{p.relays.length || '—'}</td>
        <td class="r">{lat(p.code) === null ? '—' : ms(lat(p.code))}</td>
        <td><ConfidenceBadge value={p.location_confidence} title="Location parsed from Valve's description: {p.description}" /></td>
      </tr>
      {#if open === p.code}
        <tr class="detail">
          <td></td>
          <td colspan="7">
            <div class="d">
              <div>
                <div class="eyebrow">Valve description</div>
                <p>{p.description ?? '—'}{p.tier !== null ? ` · tier ${p.tier}` : ''}{p.latitude !== null ? ` · ${p.latitude.toFixed(2)}, ${p.longitude?.toFixed(2)}` : ''}</p>
                <p class="muted small">Source: Valve GetSDRConfig, {dateTime(p.last_updated)}</p>
              </div>
              <div>
                <div class="eyebrow">Relay addresses</div>
                {#if p.relays.length}
                  <div class="relays mono">
                    {#each p.relays as r}<span>{r.cidr}<span class="muted"> udp {r.port_min ?? '?'}–{r.port_max ?? '?'}</span></span>{/each}
                  </div>
                {:else}
                  <p class="muted">Valve publishes no relay addresses for this POP.</p>
                {/if}
              </div>
            </div>
          </td>
        </tr>
      {/if}
    {/each}
  </tbody>
</table>

<style>
  .poprow { cursor: pointer; }
  .tw { width: 28px; }
  .exp { width: 24px; padding: 0; }
  .exp :global(svg) { transition: transform 120ms var(--ease); }
  .exp.o :global(svg) { transform: rotate(90deg); }
  .code { color: var(--ink-1); }
  .detail td { background: var(--panel); padding-top: 14px; padding-bottom: 16px; }
  .d { display: grid; grid-template-columns: 1fr 1.4fr; gap: var(--s5); }
  .d p { margin-top: 6px; font-size: 12.5px; color: var(--ink-2); }
  .relays { display: grid; grid-template-columns: repeat(auto-fill, minmax(220px, 1fr)); gap: 4px 16px; margin-top: 8px; font-size: 12px; }
</style>
