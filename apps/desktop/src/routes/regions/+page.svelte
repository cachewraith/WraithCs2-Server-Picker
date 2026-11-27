<script lang="ts">
  import { onMount } from 'svelte';
  import { api, errorMessage } from '$lib/services/api';
  import { app } from '$lib/stores/app.svelte';
  import { toasts } from '$lib/stores/toasts.svelte';
  import type { PopLatency, RegionsView } from '$lib/types/api';
  import PageHeader from '$lib/components/PageHeader.svelte';
  import Section from '$lib/components/Section.svelte';
  import RegionTable from '$lib/components/RegionTable.svelte';
  import AsyncState from '$lib/components/AsyncState.svelte';
  import StatusBadge from '$lib/components/StatusBadge.svelte';
  import PopLatencyTable from '$lib/components/PopLatencyTable.svelte';
  import { dateTime, relative } from '$lib/utils/format';

  let view = $state<RegionsView | null>(null);
  let loading = $state(true);
  let refreshing = $state(false);
  let measuring = $state(false);
  let error = $state<string | null>(null);
  let latencies = $state<PopLatency[]>(app.sweep?.rows ?? []);
  let search = $state('');
  let country = $state('');
  let onlyRelays = $state(true);

  async function load() {
    try {
      view = await api.regions();
      app.sdrLoaded = view.sdr.loaded;
      error = null;
    } catch (e) {
      error = errorMessage(e);
    } finally {
      loading = false;
    }
  }

  async function refresh() {
    refreshing = true;
    try {
      const s = await api.refreshSdr();
      const d = s.last_diff;
      toasts.push('success', d && (d.added_pops.length || d.removed_pops.length || d.changed_pops.length)
        ? `Updated: +${d.added_pops.length} / −${d.removed_pops.length} POPs, ${d.changed_pops.length} changed.`
        : `Revision ${s.revision ?? '?'} fetched. No POP changes.`);
    } catch (e) {
      toasts.push('error', `Could not reach Valve: ${errorMessage(e)}. Cached data stays in use.`);
    } finally {
      await load();
      refreshing = false;
    }
  }

  async function measure() {
    measuring = true;
    try {
      latencies = await api.pingPops();
      app.recordSweep(latencies);
    } catch (e) {
      toasts.push('error', errorMessage(e));
    } finally {
      measuring = false;
    }
  }

  onMount(load);

  const countries = $derived(
    [...new Map((view?.pops ?? []).map((p) => [p.country_code ?? '??', p.country_name ?? 'Unknown'])).entries()].sort((a, b) => a[1].localeCompare(b[1]))
  );
  const filtered = $derived(
    (view?.pops ?? [])
      .filter((p) => {
        if (onlyRelays && p.relays.length === 0) return false;
        if (country && (p.country_code ?? '??') !== country) return false;
        const q = search.trim().toLowerCase();
        return !q || p.code.includes(q) || (p.description ?? '').toLowerCase().includes(q) || p.relays.some((r) => r.address.startsWith(q));
      })
      .sort((a, b) => (a.country_name ?? '').localeCompare(b.country_name ?? '') || a.code.localeCompare(b.code))
  );
  const targets = $derived(view?.targets.filter((t) => t.id === 'russia' || t.id === 'cambodia') ?? []);
</script>

<div class="page">
  <PageHeader title="Server regions" description="Valve's Steam Datagram Relay sites (POPs) for CS2, straight from Valve's configuration. A POP is a relay site, not proof of where a match server runs.">
    {#snippet actions()}
      <button onclick={measure} disabled={measuring || !view?.sdr.loaded}>{measuring ? 'Measuring…' : 'Measure latency'}</button>
      <button class="primary" onclick={refresh} disabled={refreshing}>{refreshing ? 'Fetching…' : 'Refresh from Valve'}</button>
    {/snippet}
  </PageHeader>

  <AsyncState {loading} {error}>
    {#if view}
      {#if !view.sdr.loaded}
        <AsyncState empty emptyText="No relay data yet. It is one HTTPS request to api.steampowered.com." error={view.sdr.last_error}>
          {#snippet emptyAction()}<button class="primary" onclick={refresh} disabled={refreshing}>Download relay data</button>{/snippet}
        </AsyncState>
      {:else}
        <div class="source">
          <StatusBadge level={view.sdr.last_error ? 'warning' : 'good'} label={view.sdr.from_cache ? 'Cached copy' : 'Live from Valve'} quiet />
          <span>Revision <span class="mono">{view.sdr.revision ?? '?'}</span></span>
          <span title={dateTime(view.sdr.fetched_at)}>Updated {relative(view.sdr.fetched_at)}</span>
          <span>{view.sdr.pop_count} POPs · {view.sdr.pops_with_relays} with relays · {view.sdr.relay_count} addresses</span>
          <span class="mono muted">sha256 {view.sdr.sha256?.slice(0, 12)}</span>
        </div>
        {#if view.sdr.last_error}<p class="callout warn">Last refresh failed: {view.sdr.last_error}</p>{/if}
        {#if view.sdr.unknown_top_level.length}<p class="callout warn">Valve's response has new fields ({view.sdr.unknown_top_level.join(', ')}); the format may have changed.</p>{/if}

        <div class="grid g2">
          {#each targets as t}
            <Section label={t.id === 'cambodia' ? `${t.name} · your location` : t.name} boxed>
              <p class="note">{t.note}</p>
              <table>
                <thead><tr><th>Nearest POPs with relays</th><th class="r">Distance</th><th class="r">Physics floor</th></tr></thead>
                <tbody>
                  {#each t.nearest.slice(0, 5) as n}
                    <tr><td><span class="mono">{n.code}</span> <span class="dim">{n.description ?? ''}</span></td><td class="r">{n.distance_km.toLocaleString()} km</td><td class="r">≥ {n.min_fibre_rtt_ms} ms</td></tr>
                  {/each}
                </tbody>
              </table>
              <p class="muted small">Straight-line distance from {t.nearest[0]?.reference_city ?? 'the reference city'}. The floor assumes light in fibre on a straight path; real routes are slower.</p>
            </Section>
          {/each}
        </div>

        {#if latencies.length}
          <Section label="Measured from this PC" description="Lowest first.">
            <PopLatencyTable rows={latencies} limit={8} />
          </Section>
        {/if}

        <Section label="All POPs">
          {#snippet actions()}
            <input class="filter" bind:value={search} placeholder="Code, city or IP" aria-label="Search POPs" />
            <select class="filter" bind:value={country} aria-label="Country">
              <option value="">All countries</option>
              {#each countries as [code, name]}<option value={code}>{name}</option>{/each}
            </select>
            <label class="check small"><input type="checkbox" bind:checked={onlyRelays} /> With relays</label>
          {/snippet}
          <RegionTable pops={filtered} {latencies} />
          <p class="muted small" style="margin-top:10px">{filtered.length} shown. Locations are parsed from Valve's own descriptions; unrecognised names are left as Unknown.</p>
        </Section>
      {/if}
    {/if}
  </AsyncState>
</div>

<style>
  .source { display: flex; flex-wrap: wrap; gap: 8px 22px; align-items: center; font-size: 12.5px; color: var(--ink-2); padding-bottom: var(--s4); border-bottom: 1px solid var(--line); }
  .note { font-size: 12.5px; color: var(--ink-2); margin-bottom: var(--s3); }
  .filter { width: 190px; height: 30px; }
  table + p { margin-top: 10px; }
</style>
