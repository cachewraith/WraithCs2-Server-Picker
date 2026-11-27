<script lang="ts">
  import { onMount, onDestroy } from 'svelte';
  import { goto } from '$app/navigation';
  import { page } from '$app/state';
  import { listen, type UnlistenFn } from '@tauri-apps/api/event';
  import { api, errorMessage } from '$lib/services/api';
  import { app } from '$lib/stores/app.svelte';
  import type { MatchmakingReport, PopView, ProgressEvent, RegionProfile, StepStatus } from '$lib/types/api';
  import PageHeader from '$lib/components/PageHeader.svelte';
  import Section from '$lib/components/Section.svelte';
  import AsyncState from '$lib/components/AsyncState.svelte';
  import StatusBadge from '$lib/components/StatusBadge.svelte';
  import DiagnosticReport from '$lib/components/DiagnosticReport.svelte';
  import ConfirmationDialog from '$lib/components/ConfirmationDialog.svelte';
  import PopPicker from '$lib/components/PopPicker.svelte';

  let profiles = $state<RegionProfile[]>([]);
  let pops = $state<PopView[]>([]);
  let selectedId = $state<number | null>(null);
  let report = $state<MatchmakingReport | null>(null);
  let progress = $state<(ProgressEvent & { at: number })[]>([]);
  let runStart = $state(0);
  let now = $state(Date.now());
  let running = $state(false);
  let error = $state<string | null>(null);
  let loading = $state(true);

  let fVpn = $state<number | null>(null);
  let fCountry = $state('');
  let fNotes = $state('');
  let fBlocked = $state<string[]>([]);
  let saveState = $state<'idle' | 'saving' | 'saved' | 'error'>('idle');
  let pickerOpen = $state(false);
  let ticker: ReturnType<typeof setInterval> | undefined;
  let unlisten: UnlistenFn | null = null;

  const selected = $derived(profiles.find((p) => p.id === selectedId) ?? null);
  const usesVpn = $derived(selected?.profile_type === 'russia_vpn' || selected?.profile_type === 'custom_vpn');
  const vpnView = $derived(app.vpnProfiles.find((v) => v.profile.id === fVpn) ?? null);
  const vpnReady = $derived(!!vpnView?.runtime.up && vpnView.runtime.carries_internet);

  const typeInfo: Record<string, { label: string; text: string }> = {
    direct: { label: 'No VPN', text: 'Baseline from your real connection.' },
    russia_vpn: { label: 'VPN · Russia', text: 'Checks a WireGuard exit in Russia.' },
    custom_vpn: { label: 'VPN · any country', text: 'Checks any other WireGuard exit.' },
    diagnostic: { label: 'Measure only', text: 'Pings every Valve POP, no verdict.' }
  };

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

  onMount(async () => {
    unlisten = await listen<ProgressEvent>('diagnostics:progress', (e) => {
      if (e.payload.step === 'done') return;
      const item = { ...e.payload, at: Date.now() };
      const i = progress.findIndex((p) => p.step === e.payload.step);
      progress = i >= 0 ? progress.map((p, j) => (j === i ? { ...item, at: p.at } : p)) : [...progress, item];
    });
    try {
      profiles = await api.regionProfiles();
      pops = (await api.regions()).pops.filter((p) => p.relays.length > 0);
      const want = page.url.searchParams.get('profile');
      selectedId =
        profiles.find((p) => p.profile_type === want)?.id ?? app.settings?.active_profile_id ?? profiles.find((p) => p.profile_type === 'russia_vpn')?.id ?? profiles[0]?.id ?? null;
      loadForm(selected);
      const last = await api.latestReport('matchmaking');
      if (last) report = JSON.parse(last.report_json) as MatchmakingReport;
    } catch (e) {
      error = errorMessage(e);
    } finally {
      loading = false;
    }
    if (page.url.searchParams.get('run') === '1') void runDiagnostics();
  });
  onDestroy(() => {
    unlisten?.();
    clearInterval(ticker);
  });

  async function select(id: number) {
    selectedId = id;
    loadForm(selected);
    if (app.settings && app.settings.active_profile_id !== id) await app.saveSettings({ ...app.settings, active_profile_id: id }).catch(() => {});
  }

  let saveTimer: ReturnType<typeof setTimeout> | undefined;
  function scheduleSave() {
    clearTimeout(saveTimer);
    saveState = 'saving';
    saveTimer = setTimeout(save, 450);
  }
  async function save() {
    if (!selected) return;
    try {
      const updated = await api.updateRegionProfile(selected.id, {
        country_code: fCountry.trim() || null,
        vpn_profile_id: usesVpn ? fVpn : null,
        blocked_pops: fBlocked,
        notes: fNotes.trim() || null
      });
      profiles = profiles.map((p) => (p.id === updated.id ? updated : p));
      saveState = 'saved';
    } catch (e) {
      saveState = 'error';
      error = errorMessage(e);
    }
  }

  async function runDiagnostics() {
    if (!selected) return;
    running = true;
    progress = [];
    error = null;
    runStart = Date.now();
    ticker = setInterval(() => (now = Date.now()), 250);
    try {
      report = await api.runMatchmaking(selected.id);
      app.recordSweep(report.answers.pop_latencies);
      if (report.profile.profile_type === 'direct') app.baselineDone = true;
      void app.refreshStatus();
    } catch (e) {
      error = errorMessage(e);
    } finally {
      running = false;
      clearInterval(ticker);
    }
  }

  const stepNames: Record<string, string> = {
    vpn_profile: 'VPN profile', vpn_config: 'WireGuard config', routing: 'Routing', interface: 'Interface', public_ip: 'Public IP',
    exit_country: 'Exit country', dns_leak: 'DNS leak check', sdr: 'Valve relay data', relay_routing: 'Route to relays', baseline: 'Baseline', pop_latency: 'POP latency sweep'
  };
  const lvl = (s: StepStatus) => s;
</script>

<div class="page">
  <PageHeader title="Matchmaking diagnostics" description="Checks whether your connection looks like it comes from your target country, and measures what CS2 would see. Nothing on your system is changed.">
    {#snippet meta()}<p class="muted small">It cannot force Russian matchmaking: Valve picks the data center, and its relay network currently lists no site inside Russia.</p>{/snippet}
  </PageHeader>

  <AsyncState {loading} {error}>
    <div class="flow">
      <aside class="setup">
        <Section label="1 · Profile">
          <div class="profiles" role="radiogroup" aria-label="Matchmaking profile">
            {#each profiles as p}
              <button class="prof" class:sel={p.id === selectedId} role="radio" aria-checked={p.id === selectedId} onclick={() => select(p.id)}>
                <span class="radio" aria-hidden="true"></span>
                <span class="pt"><span class="pn">{p.name}</span><span class="pd">{typeInfo[p.profile_type]?.text}</span></span>
                <span class="tag mono">{typeInfo[p.profile_type]?.label}</span>
              </button>
            {/each}
          </div>
        </Section>

        {#if selected}
          <Section label="2 · Configure">
            {#snippet actions()}
              <span class="muted small" aria-live="polite">{saveState === 'saving' ? 'Saving…' : saveState === 'saved' ? 'Saved' : saveState === 'error' ? 'Not saved' : ''}</span>
            {/snippet}
            <div class="form">
              {#if usesVpn}
                <label class="field"><span>WireGuard profile</span>
                  <select bind:value={fVpn} onchange={scheduleSave}>
                    <option value={null}>None selected</option>
                    {#each app.vpnProfiles as v}<option value={v.profile.id}>{v.profile.name} · {v.profile.interface_name}</option>{/each}
                  </select>
                  {#if app.vpnProfiles.length === 0}
                    <span class="hint">No profiles yet. <a href="/vpn">Import one from your VPN provider</a>.</span>
                  {:else if vpnView}
                    <span class="hint">{vpnReady ? 'Connected and routing traffic.' : 'Not connected.'} {#if !vpnReady}<a href="/vpn">Connect it</a> before running.{/if}</span>
                  {/if}
                </label>
              {/if}
              <label class="field"><span>Target country</span>
                <input bind:value={fCountry} oninput={scheduleSave} maxlength="2" placeholder={selected.profile_type === 'russia_vpn' ? 'RU' : 'optional, e.g. RU'} />
              </label>
              <div class="field">
                <span>Region filter</span>
                <div class="spread filt">
                  <span class="dim small">{fBlocked.length ? `${fBlocked.length} POP${fBlocked.length > 1 ? 's' : ''} selected to block` : 'None (recommended to start)'}</span>
                  <button class="sm" onclick={() => (pickerOpen = true)}>{fBlocked.length ? 'Edit' : 'Choose'}</button>
                </div>
                {#if fBlocked.length}<button class="link small" onclick={() => goto(`/firewall?block=${fBlocked.join(',')}`)}>Preview these rules on the Firewall page →</button>{/if}
              </div>
              <label class="field"><span>Notes</span><textarea rows="2" bind:value={fNotes} oninput={scheduleSave}></textarea></label>
            </div>
          </Section>
        {/if}
      </aside>

      <div class="results">
        <Section label="3 · Run">
          <div class="runbar">
            <div class="stack" style="gap:4px">
              <h2>{selected?.name ?? 'Choose a profile'}</h2>
              <span class="dim small">{usesVpn && !vpnReady ? 'Your VPN is not connected; the report will say so.' : 'About 10–20 seconds. Pings one relay per Valve POP.'}</span>
            </div>
            <button class="primary" onclick={runDiagnostics} disabled={running || !selected}>{running ? 'Running…' : report ? 'Run again' : 'Run diagnostics'}</button>
          </div>
          {#if running || (progress.length > 0 && !report)}
            <ol class="timeline" aria-live="polite">
              {#each progress as p, i}
                <li>
                  <span class="t mono">{(((progress[i + 1]?.at ?? (running ? now : p.at)) - runStart) / 1000).toFixed(1)}s</span>
                  <StatusBadge level={lvl(p.status)} label={stepNames[p.step] ?? p.step} />
                  <span class="d">{p.detail}</span>
                </li>
              {/each}
            </ol>
          {/if}
        </Section>

        {#if report && !running}
          <Section label="4 · Result">
            {#snippet actions()}<a class="btn" href="/history?new=1">Record your next match</a>{/snippet}
            <DiagnosticReport {report} />
          </Section>
        {/if}

        <Section label="Guide">
          <details>
            <summary>First Russian VPN test, step by step</summary>
            <ol class="guide">
              <li>Get a WireGuard configuration with a Russian exit from a provider you trust.</li>
              <li>Run <strong>Direct Connection</strong> once as your baseline.</li>
              <li>Import the file under <a href="/vpn">VPN profiles</a>, set the expected exit to RU, review the preview and connect.</li>
              <li>Select <strong>Russia VPN</strong>, assign the profile, run. Look for: exit RU, routing through the tunnel, no DNS leak, and the lowest-latency POPs being the European/Nordic ones.</li>
              <li>Optionally count relay traffic on the <a href="/firewall">Firewall</a> page while you queue.</li>
              <li>Record the match under <a href="/history">Match history</a>. Leave the server location Unknown unless you confirmed it.</li>
            </ol>
          </details>
        </Section>
      </div>
    </div>
  </AsyncState>
</div>

<ConfirmationDialog bind:open={pickerOpen} title="POPs to block in this profile" confirmLabel="Done" wide onconfirm={() => { pickerOpen = false; scheduleSave(); }}>
  <p class="dim small">Selected POPs become unreachable for CS2 only after you apply the rules on the Firewall page. Blocking removes data centers; it never selects one.</p>
  <PopPicker {pops} bind:block={fBlocked} modes={['off', 'block']} height={380} />
</ConfirmationDialog>

<style>
  .flow { display: grid; grid-template-columns: 340px minmax(0, 1fr); gap: var(--s6); align-items: start; }
  .setup { display: flex; flex-direction: column; gap: var(--s5); position: sticky; top: 88px; }
  .results { display: flex; flex-direction: column; gap: var(--s6); min-width: 0; }
  .profiles { display: flex; flex-direction: column; gap: 6px; }
  .prof { all: unset; box-sizing: border-box; display: grid; grid-template-columns: 16px 1fr auto; align-items: center; gap: 10px; padding: 10px 12px; border: 1px solid var(--line); border-radius: var(--r); cursor: pointer; }
  .prof:hover { background: var(--panel); }
  .prof:focus-visible { outline: 2px solid var(--accent); }
  .prof.sel { border-color: var(--ink-2); background: var(--panel); }
  .radio { width: 14px; height: 14px; border-radius: 50%; border: 1.5px solid var(--ink-3); }
  .sel .radio { border: 4px solid var(--ink-1); }
  .pt { display: flex; flex-direction: column; gap: 1px; min-width: 0; }
  .pn { font-weight: 500; }
  .pd { font-size: 11.5px; color: var(--ink-3); }
  .tag { font-size: 10.5px; color: var(--ink-3); text-transform: uppercase; letter-spacing: 0.04em; }
  .form { display: flex; flex-direction: column; gap: var(--s4); }
  .filt { border: 1px solid var(--line); border-radius: var(--r); padding: 6px 6px 6px 10px; }
  .runbar { display: flex; justify-content: space-between; align-items: center; gap: var(--s4); padding: var(--s4) var(--s5); border: 1px solid var(--line); border-radius: 8px; background: var(--panel); }
  .timeline { list-style: none; margin: var(--s4) 0 0; padding: 0; }
  .timeline li { display: grid; grid-template-columns: 52px 200px 1fr; gap: 12px; align-items: center; padding: 7px 0; border-top: 1px solid var(--line); }
  .t { color: var(--ink-3); font-size: 11.5px; }
  .d { color: var(--ink-2); font-size: 12px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .guide { margin: 12px 0 0; padding-left: 20px; color: var(--ink-2); display: flex; flex-direction: column; gap: 6px; font-size: 13px; }
  @media (max-width: 1150px) { .flow { grid-template-columns: 1fr; } .setup { position: static; } }
</style>
