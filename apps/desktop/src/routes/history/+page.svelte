<script lang="ts">
  import { onMount } from 'svelte';
  import { page } from '$app/state';
  import { api, errorMessage } from '$lib/services/api';
  import { app } from '$lib/stores/app.svelte';
  import { toasts } from '$lib/stores/toasts.svelte';
  import type { MatchMode, MatchResult, MatchSession, PopView, VpnProfile } from '$lib/types/api';
  import PageHeader from '$lib/components/PageHeader.svelte';
  import Section from '$lib/components/Section.svelte';
  import AsyncState from '$lib/components/AsyncState.svelte';
  import MatchHistoryTable from '$lib/components/MatchHistoryTable.svelte';
  import ConfirmationDialog from '$lib/components/ConfirmationDialog.svelte';
  import Readout from '$lib/components/Readout.svelte';

  let sessions = $state<MatchSession[]>([]);
  let vpns = $state<VpnProfile[]>([]);
  let pops = $state<PopView[]>([]);
  let loading = $state(true);
  let error = $state<string | null>(null);
  let formOpen = $state(false);
  let saving = $state(false);

  const localNow = () => {
    const d = new Date();
    d.setMinutes(d.getMinutes() - d.getTimezoneOffset());
    return d.toISOString().slice(0, 16);
  };
  const blank = () => ({
    mode: 'premier' as MatchMode, vpnId: null as number | null, ipCountry: '', serverCountry: '', serverLocation: '', serverIp: '',
    relayPop: '', ping: '', loss: '', result: 'unknown' as MatchResult, notes: '', playedAt: localNow()
  });
  let f = $state(blank());

  function openForm() {
    f = blank();
    const connected = (app.status?.wireguard ?? []).find((w) => w.profile_id !== null && w.name === app.status?.vpn_full_tunnel);
    f.vpnId = connected?.profile_id ?? null;
    f.ipCountry = app.publicIp?.info.country_code ?? '';
    f.relayPop = app.sweep?.rows[0]?.code ?? '';
    formOpen = true;
  }

  onMount(async () => {
    try {
      [sessions, vpns] = await Promise.all([api.sessions(), api.vpnProfiles().then((v) => v.map((x) => x.profile))]);
      pops = (await api.regions()).pops;
    } catch (e) {
      error = errorMessage(e);
    } finally {
      loading = false;
    }
    if (page.url.searchParams.get('new') === '1') openForm();
  });

  const num = (s: string | number) => (String(s).trim() === '' ? null : Number(s));
  async function save() {
    saving = true;
    try {
      await api.recordSession({
        mode: f.mode, vpn_profile_id: f.vpnId, public_ip_country: f.ipCountry || null, server_country: f.serverCountry || null,
        server_location: f.serverLocation || null, server_ip: f.serverIp || null, relay_pop: f.relayPop || null,
        ping_ms: num(f.ping), packet_loss: num(f.loss), result: f.result, notes: f.notes || null, played_at: new Date(f.playedAt).toISOString()
      });
      formOpen = false;
      sessions = await api.sessions();
      toasts.push('success', 'Match recorded.');
    } catch (e) {
      toasts.push('error', errorMessage(e));
    } finally {
      saving = false;
    }
  }

  async function remove(id: number) {
    try {
      await api.deleteSession(id);
      sessions = sessions.filter((s) => s.id !== id);
    } catch (e) {
      toasts.push('error', errorMessage(e));
    }
  }

  const pings = $derived(sessions.map((s) => s.ping_ms).filter((p): p is number => p !== null));
  const median = $derived(pings.length ? [...pings].sort((a, b) => a - b)[Math.floor(pings.length / 2)] ?? null : null);
</script>

<div class="page">
  <PageHeader title="Match history" description="Your record of what actually happened in real matches. Fill in only what you saw in game; unknown stays unknown.">
    {#snippet actions()}<button class="primary" onclick={openForm}>Record a match</button>{/snippet}
  </PageHeader>

  <AsyncState {loading} {error}>
    {#if sessions.length}
      <div class="sum">
        <Readout label="Matches recorded" value={String(sessions.length)} />
        <Readout label="Confirmed Russian server" value={String(sessions.filter((s) => s.result === 'russian_server').length)} />
        <Readout label="Location unknown" value={String(sessions.filter((s) => s.result === 'unknown').length)} />
        <Readout label="Median in-game ping" value={median === null ? '—' : median.toFixed(0)} unit="ms" />
      </div>
      <Section label="Records">
        <MatchHistoryTable {sessions} vpnProfiles={vpns} ondelete={remove} />
      </Section>
    {:else}
      <AsyncState empty emptyText="No matches recorded yet. After a match, note the in-game ping and what the console showed.">
        {#snippet emptyAction()}<button class="primary" onclick={openForm}>Record a match</button>{/snippet}
      </AsyncState>
    {/if}
  </AsyncState>
</div>

<ConfirmationDialog bind:open={formOpen} wide title="Record a match" confirmLabel="Save" busy={saving} onconfirm={save}>
  <div class="grid g3">
    <label class="field"><span>Mode</span>
      <select bind:value={f.mode}><option value="premier">Premier</option><option value="competitive">Competitive</option><option value="wingman">Wingman</option><option value="casual">Casual</option><option value="deathmatch">Deathmatch</option><option value="other">Other</option></select>
    </label>
    <label class="field"><span>Played at</span><input type="datetime-local" bind:value={f.playedAt} /></label>
    <label class="field"><span>Route</span>
      <select bind:value={f.vpnId}><option value={null}>Direct (no VPN)</option>{#each vpns as v}<option value={v.id}>{v.name}</option>{/each}</select>
    </label>
    <label class="field"><span>Public IP country</span><input bind:value={f.ipCountry} maxlength="2" placeholder="e.g. RU" /></label>
    <label class="field"><span>Relay POP</span>
      <select bind:value={f.relayPop}><option value="">Unknown</option>{#each pops as p}<option value={p.code}>{p.code} · {p.description}</option>{/each}</select>
    </label>
    <label class="field"><span>In-game ping (ms)</span><input type="number" min="0" max="10000" bind:value={f.ping} /></label>
    <label class="field"><span>Packet loss (%)</span><input type="number" min="0" max="100" step="0.1" bind:value={f.loss} /></label>
    <label class="field"><span>Server country</span><input bind:value={f.serverCountry} maxlength="2" placeholder="only if confirmed" /></label>
    <label class="field"><span>Server IP</span><input bind:value={f.serverIp} class="mono" placeholder="only if shown" /></label>
  </div>
  <label class="field"><span>Server location as shown in game</span><input bind:value={f.serverLocation} maxlength="120" /></label>
  <label class="field"><span>Result</span>
    <select bind:value={f.result}>
      <option value="unknown">Unknown</option>
      <option value="russian_server">Russian server (confirmed; requires server country RU)</option>
      <option value="other_server">Other server</option>
      <option value="failed_to_queue">Couldn't queue</option>
    </select>
  </label>
  <label class="field"><span>Notes</span><input bind:value={f.notes} maxlength="2000" /></label>
  <p class="muted small">Sources you can trust: the scoreboard ping, CS2's network graph and the console (for example <code>status</code>). With Valve's relay network the console usually shows relay details, not the real server address.</p>
</ConfirmationDialog>

<style>
  .sum { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: var(--s5); padding-bottom: var(--s5); border-bottom: 1px solid var(--line); }
  .sum > :global(*:not(:first-child)) { border-left: 1px solid var(--line); padding-left: var(--s5); }
</style>
