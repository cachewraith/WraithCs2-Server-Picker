<script lang="ts">
  import { onMount } from 'svelte';
  import { api, errorMessage } from '$lib/services/api';
  import { toasts } from '$lib/stores/toasts.svelte';
  import type { PopLatency, RegionsView } from '$lib/types/api';
  import Panel from '$lib/components/Panel.svelte';
  import RegionCard from '$lib/components/RegionCard.svelte';
  import AsyncState from '$lib/components/AsyncState.svelte';
  import StatusBadge from '$lib/components/StatusBadge.svelte';
  import PopLatencyTable from '$lib/components/PopLatencyTable.svelte';
  import { dateTime, relative } from '$lib/utils/format';

  let view = $state<RegionsView | null>(null);
  let loading = $state(true);
  let refreshing = $state(false);
  let measuring = $state(false);
  let error = $state<string | null>(null);
  let latencies = $state<PopLatency[]>([]);
  let search = $state('');
  let country = $state('');
  let onlyRelays = $state(true);

  async function load() {
    loading = true;
    try {
      view = await api.regions();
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
        ? `SDR config updated: +${d.added_pops.length} / -${d.removed_pops.length} POPs, ${d.changed_pops.length} changed`
        : `SDR config fetched (revision ${s.revision ?? '?'}). No POP changes.`);
      await load();
    } catch (e) {
      toasts.push('error', `Could not fetch the SDR config: ${errorMessage(e)}. Cached data (if any) is still shown.`);
      await load();
    } finally {
      refreshing = false;
    }
  }

  async function measure() {
    measuring = true;
    try {
      latencies = await api.pingPops();
    } catch (e) {
      toasts.push('error', errorMessage(e));
    } finally {
      measuring = false;
    }
  }

  onMount(load);

  const countries = $derived(
    [...new Map((view?.pops ?? []).map((p) => [p.country_code ?? '??', p.country_name ?? p.country_code ?? 'Unknown'])).entries()].sort((a, b) => a[1].localeCompare(b[1]))
  );
  const filtered = $derived(
    (view?.pops ?? []).filter((p) => {
      if (onlyRelays && p.relays.length === 0) return false;
      if (country && (p.country_code ?? '??') !== country) return false;
      const q = search.trim().toLowerCase();
      return !q || p.code.includes(q) || (p.description ?? '').toLowerCase().includes(q) || p.relays.some((r) => r.address.startsWith(q));
    })
  );
  const latencyFor = (code: string) => latencies.find((l) => l.code === code)?.stats.avg_ms ?? null;
</script>

<div class="page">
  <div class="page-header">
    <div>
      <h1>Server Regions</h1>
      <p>Valve Steam Datagram Relay points of presence (POPs) for CS2, from Valve's GetSDRConfig endpoint. A POP is a relay site, not proof of where a match server runs.</p>
    </div>
    <div class="row">
      <button onclick={measure} disabled={measuring || !view?.sdr.loaded}>{measuring ? 'Measuring…' : 'Measure latency'}</button>
      <button class="primary" onclick={refresh} disabled={refreshing}>{refreshing ? 'Fetching…' : 'Refresh from Valve'}</button>
    </div>
  </div>

  <AsyncState {loading} {error}>
    {#if view}
      <Panel title="Data source">
        {#if view.sdr.loaded}
          <div class="row" style="gap:24px">
            <StatusBadge level={view.sdr.last_error ? 'warning' : 'good'} label={view.sdr.from_cache ? 'Loaded from local cache' : 'Fetched from Valve'} />
            <span>Revision <span class="mono">{view.sdr.revision ?? '?'}</span></span>
            <span>Last successful update: {dateTime(view.sdr.fetched_at)} ({relative(view.sdr.fetched_at)})</span>
            <span>{view.sdr.pop_count} POPs · {view.sdr.pops_with_relays} with relays · {view.sdr.relay_count} relay addresses</span>
          </div>
          <div class="muted small mono" style="margin-top:6px">{view.sdr.source_url} · sha256 {view.sdr.sha256?.slice(0, 16)}…</div>
          {#if view.sdr.last_error}<div class="note" style="margin-top:8px">Last refresh failed: {view.sdr.last_error}</div>{/if}
          {#if view.sdr.warnings.length}<div class="note" style="margin-top:8px">Parser skipped {view.sdr.warnings.length} invalid entries: {view.sdr.warnings.slice(0, 3).join('; ')}</div>{/if}
          {#if view.sdr.unknown_top_level.length}<div class="note" style="margin-top:8px">New fields in Valve's response (format may have changed): {view.sdr.unknown_top_level.join(', ')}</div>{/if}
        {:else}
          <AsyncState error={view.sdr.last_error} empty emptyText="No SDR data yet. Press 'Refresh from Valve' to download it (one HTTPS request to api.steampowered.com)." />
        {/if}
      </Panel>

      {#if view.targets.length}
        <div class="grid cols-2">
          {#each view.targets.filter((t) => t.id === 'russia' || t.id === 'cambodia') as t}
            <Panel title={t.name} subtitle={t.pops_in_country.length ? `POPs in country: ${t.pops_in_country.join(', ')}` : 'No Valve POP in this country'}>
              <p class="note">{t.note}</p>
              <table style="margin-top:10px">
                <thead><tr><th>Nearest POPs with relays</th><th>From</th><th class="num">Distance</th><th class="num">Physical minimum RTT</th></tr></thead>
                <tbody>
                  {#each t.nearest as n}
                    <tr><td><span class="mono">{n.code}</span> {n.description ?? ''}</td><td>{n.reference_city}</td><td class="num">{n.distance_km.toLocaleString()} km</td><td class="num">≥ {n.min_fibre_rtt_ms} ms</td></tr>
                  {/each}
                </tbody>
              </table>
              <p class="muted small" style="margin-top:6px">Distance is great-circle from a reference city; the minimum RTT assumes a straight fibre path (~200 km/ms). Real paths are longer.</p>
            </Panel>
          {/each}
        </div>
      {/if}

      {#if latencies.length}
        <Panel title="Measured latency from this machine">
          <PopLatencyTable rows={latencies} />
        </Panel>
      {/if}

      <div class="row filters" role="search">
        <label>Search<input bind:value={search} placeholder="code, city or IP" /></label>
        <label>Country
          <select bind:value={country}>
            <option value="">All countries</option>
            {#each countries as [code, name]}<option value={code}>{name}</option>{/each}
          </select>
        </label>
        <label class="inline"><input type="checkbox" bind:checked={onlyRelays} /> Only POPs with published relays</label>
        <span class="muted small">{filtered.length} shown</span>
      </div>

      <div class="grid cols-3">
        {#each filtered as pop (pop.code)}
          <RegionCard {pop} latency={latencyFor(pop.code)} />
        {/each}
      </div>
    {/if}
  </AsyncState>
</div>

<style>
  .filters { align-items: flex-end; gap: 16px; }
</style>
