<script lang="ts">
  import { onMount, onDestroy } from 'svelte';
  import { goto } from '$app/navigation';
  import { listen, type UnlistenFn } from '@tauri-apps/api/event';
  import { api, errorMessage } from '$lib/services/api';
  import { app } from '$lib/stores/app.svelte';
  import { toasts } from '$lib/stores/toasts.svelte';
  import type { MatchmakingReport, PopView, ProgressEvent, RegionProfile, VpnProfileView } from '$lib/types/api';
  import Panel from '$lib/components/Panel.svelte';
  import AsyncState from '$lib/components/AsyncState.svelte';
  import StatusBadge from '$lib/components/StatusBadge.svelte';
  import DiagnosticReport from '$lib/components/DiagnosticReport.svelte';

  let profiles = $state<RegionProfile[]>([]);
  let vpns = $state<VpnProfileView[]>([]);
  let pops = $state<PopView[]>([]);
  let selectedId = $state<number | null>(null);
  let report = $state<MatchmakingReport | null>(null);
  let progress = $state<ProgressEvent[]>([]);
  let running = $state(false);
  let error = $state<string | null>(null);
  let loading = $state(true);

  // edit form
  let fVpn = $state<number | null>(null);
  let fCountry = $state('');
  let fNotes = $state('');
  let fBlocked = $state<string[]>([]);
  let saving = $state(false);

  let unlisten: UnlistenFn | null = null;

  const selected = $derived(profiles.find((p) => p.id === selectedId) ?? null);
  const usesVpn = $derived(selected?.profile_type === 'russia_vpn' || selected?.profile_type === 'custom_vpn');

  function loadForm(p: RegionProfile | null) {
    fVpn = p?.vpn_profile_id ?? null;
    fCountry = p?.country_code ?? '';
    fNotes = p?.notes ?? '';
    try {
      fBlocked = p ? (JSON.parse(p.blocked_pops) as string[]) : [];
    } catch {
      fBlocked = [];
    }
  }

  async function load() {
    loading = true;
    try {
      [profiles, vpns] = await Promise.all([api.regionProfiles(), api.vpnProfiles()]);
      pops = (await api.regions()).pops.filter((p) => p.relays.length > 0);
      selectedId = app.settings?.active_profile_id ?? profiles.find((p) => p.profile_type === 'russia_vpn')?.id ?? profiles[0]?.id ?? null;
      loadForm(profiles.find((p) => p.id === selectedId) ?? null);
      const last = await api.latestReport('matchmaking');
      if (last) report = JSON.parse(last.report_json) as MatchmakingReport;
      error = null;
    } catch (e) {
      error = errorMessage(e);
    } finally {
      loading = false;
    }
  }

  onMount(async () => {
    unlisten = await listen<ProgressEvent>('diagnostics:progress', (e) => {
      if (e.payload.step === 'done') return;
      const i = progress.findIndex((p) => p.step === e.payload.step);
      progress = i >= 0 ? progress.map((p, j) => (j === i ? e.payload : p)) : [...progress, e.payload];
    });
    await load();
  });
  onDestroy(() => unlisten?.());

  function select(id: number) {
    selectedId = id;
    loadForm(profiles.find((p) => p.id === id) ?? null);
  }

  async function save() {
    if (!selected) return;
    saving = true;
    try {
      const updated = await api.updateRegionProfile(selected.id, {
        country_code: fCountry.trim() || null,
        vpn_profile_id: usesVpn ? fVpn : null,
        blocked_pops: fBlocked,
        notes: fNotes.trim() || null
      });
      profiles = profiles.map((p) => (p.id === updated.id ? updated : p));
      if (app.settings) await app.saveSettings({ ...app.settings, active_profile_id: updated.id });
      toasts.push('success', `Saved "${updated.name}" and selected it as the active profile.`);
    } catch (e) {
      toasts.push('error', errorMessage(e));
    } finally {
      saving = false;
    }
  }

  async function runDiagnostics() {
    if (!selected) return;
    running = true;
    progress = [];
    error = null;
    try {
      report = await api.runMatchmaking(selected.id);
      void app.refreshStatus();
    } catch (e) {
      error = errorMessage(e);
    } finally {
      running = false;
    }
  }

  function previewFilter() {
    const q = new URLSearchParams({ block: fBlocked.join(',') });
    void goto(`/firewall?${q.toString()}`);
  }

  const typeLabel: Record<string, string> = { direct: 'No VPN', russia_vpn: 'VPN · target RU', custom_vpn: 'VPN · custom', diagnostic: 'Measure only' };
</script>

<div class="page">
  <div class="page-header">
    <div>
      <h1>Matchmaking diagnostics</h1>
      <p>
        Checks whether your connection looks like it comes from your target country, and measures what CS2 would see. It changes
        nothing on your system. It cannot force Russian matchmaking: Valve's matchmaker picks the data center, and Valve's SDR config currently lists no POP inside Russia.
      </p>
    </div>
  </div>

  <AsyncState {loading} {error}>
    <div class="layout">
      <div class="col">
        <Panel title="Profiles">
          <ul class="profiles" role="listbox" aria-label="Matchmaking profiles">
            {#each profiles as p}
              <li>
                <button class="profile" class:sel={p.id === selectedId} role="option" aria-selected={p.id === selectedId} onclick={() => select(p.id)}>
                  <span class="pname">{p.name}</span>
                  <span class="muted small">{typeLabel[p.profile_type]}{p.country_code ? ` · ${p.country_code}` : ''}{app.settings?.active_profile_id === p.id ? ' · active' : ''}</span>
                </button>
              </li>
            {/each}
          </ul>
        </Panel>

        {#if selected}
          <Panel title="Configure “{selected.name}”">
            <form class="form" onsubmit={(e) => { e.preventDefault(); void save(); }}>
              {#if usesVpn}
                <label>WireGuard profile
                  <select bind:value={fVpn}>
                    <option value={null}>— none selected —</option>
                    {#each vpns as v}<option value={v.profile.id}>{v.profile.name} ({v.profile.interface_name}{v.profile.expected_country ? `, ${v.profile.expected_country}` : ''})</option>{/each}
                  </select>
                </label>
                {#if vpns.length === 0}<p class="note">No VPN profiles yet. <a href="/vpn">Import a WireGuard configuration</a> from your provider first.</p>{/if}
              {/if}
              <label>Target country (ISO code)
                <input bind:value={fCountry} maxlength="2" placeholder={selected.profile_type === 'russia_vpn' ? 'RU' : 'optional'} />
              </label>
              <label>Optional region filter: POPs to block
                <select multiple size="6" bind:value={fBlocked}>
                  {#each pops as p}<option value={p.code}>{p.code} — {p.description}</option>{/each}
                </select>
              </label>
              <p class="muted small">Blocking is opt-in and always previewed on the Firewall page before anything changes. It only removes data centers from CS2's reach; it does not pick one.</p>
              <label>Notes<textarea rows="2" bind:value={fNotes}></textarea></label>
              <div class="row">
                <button type="submit" disabled={saving}>{saving ? 'Saving…' : 'Save & make active'}</button>
                <button type="button" onclick={previewFilter} disabled={fBlocked.length === 0}>Preview region filter</button>
              </div>
            </form>
          </Panel>
        {/if}
      </div>

      <div class="col wide">
        <Panel title="Run diagnostics" subtitle={selected ? `${selected.name} · ${typeLabel[selected.profile_type]}` : ''}>
          {#snippet actions()}
            <button class="primary" onclick={runDiagnostics} disabled={running || !selected}>{running ? 'Running…' : 'Run diagnostics'}</button>
          {/snippet}
          {#if running || (progress.length && !report)}
            <ol class="progress" aria-live="polite">
              {#each progress as p}<li><StatusBadge level={p.status} label={p.step.replace('_', ' ')} /> <span class="secondary small">{p.detail}</span></li>{/each}
            </ol>
          {/if}
          {#if report && !running}
            <DiagnosticReport {report} />
            <div class="row" style="margin-top:12px">
              <a href="/history">Record what actually happened in the next match →</a>
            </div>
          {:else if !running}
            <p class="muted">No report yet. Connect your VPN profile first if this profile uses one, then run the diagnostics. About 10–20 seconds; it pings one relay per Valve POP.</p>
          {/if}
        </Panel>

        <Panel title="First Russian VPN test" subtitle="Suggested procedure">
          <ol class="guide">
            <li>Get a WireGuard configuration with a Russian exit from a VPN provider you trust. Do not use credentials you do not own.</li>
            <li>Run this page once with <strong>Direct Connection</strong> to record a baseline from Cambodia.</li>
            <li>Import the file on <a href="/vpn">VPN Profiles</a>, set the expected country to <span class="mono">RU</span>, and connect after reviewing the preview.</li>
            <li>Select <strong>Russia VPN</strong> here, assign the profile, and run diagnostics. Check that the exit country estimate is RU, routing goes through the tunnel, and the nearest-latency POPs are the European/Nordic ones.</li>
            <li>Optional: enable relay observation on the <a href="/firewall">Firewall</a> page, then queue in CS2.</li>
            <li>After the match, record the in-game ping and what the console showed in <a href="/history">Match History</a>. Leave the server location as “Unknown” unless you confirmed it.</li>
          </ol>
        </Panel>
      </div>
    </div>
  </AsyncState>
</div>

<style>
  .layout { display: grid; grid-template-columns: 340px minmax(0, 1fr); gap: var(--space-4); align-items: start; }
  .col { display: flex; flex-direction: column; gap: var(--space-4); min-width: 0; }
  .profiles { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 4px; }
  .profile { width: 100%; text-align: left; display: flex; flex-direction: column; align-items: flex-start; gap: 2px; background: transparent; border-color: var(--border); }
  .profile.sel { border-color: var(--accent); background: var(--accent-weak); }
  .pname { font-weight: 600; }
  .form { display: flex; flex-direction: column; gap: 10px; }
  .progress { list-style: none; padding: 0; margin: 0 0 8px; display: flex; flex-direction: column; gap: 6px; }
  .guide { margin: 0; padding-left: 20px; display: flex; flex-direction: column; gap: 6px; color: var(--text-2); }
  @media (max-width: 1150px) { .layout { grid-template-columns: 1fr; } }
</style>
