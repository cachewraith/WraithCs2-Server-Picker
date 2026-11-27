<script lang="ts">
  import { onMount } from 'svelte';
  import { api, errorMessage } from '$lib/services/api';
  import { app } from '$lib/stores/app.svelte';
  import { toasts } from '$lib/stores/toasts.svelte';
  import type { MatchMode, MatchResult, MatchSession, PopView, VpnProfile } from '$lib/types/api';
  import Panel from '$lib/components/Panel.svelte';
  import AsyncState from '$lib/components/AsyncState.svelte';
  import MatchHistoryTable from '$lib/components/MatchHistoryTable.svelte';

  let sessions = $state<MatchSession[]>([]);
  let vpns = $state<VpnProfile[]>([]);
  let pops = $state<PopView[]>([]);
  let loading = $state(true);
  let error = $state<string | null>(null);
  let saving = $state(false);

  const localNow = () => {
    const d = new Date();
    d.setMinutes(d.getMinutes() - d.getTimezoneOffset());
    return d.toISOString().slice(0, 16);
  };

  let mode = $state<MatchMode>('premier');
  let vpnId = $state<number | null>(null);
  let ipCountry = $state('');
  let serverCountry = $state('');
  let serverLocation = $state('');
  let serverIp = $state('');
  let relayPop = $state('');
  let ping = $state('');
  let loss = $state('');
  let result = $state<MatchResult>('unknown');
  let notes = $state('');
  let playedAt = $state(localNow());

  async function load() {
    loading = true;
    try {
      [sessions, vpns] = await Promise.all([api.sessions(), api.vpnProfiles().then((v) => v.map((x) => x.profile))]);
      pops = (await api.regions()).pops;
      const connected = (app.status?.wireguard ?? []).find((w) => w.profile_id !== null && w.name === app.status?.vpn_full_tunnel);
      vpnId = connected?.profile_id ?? null;
      ipCountry = app.publicIp?.info.country_code ?? '';
      error = null;
    } catch (e) {
      error = errorMessage(e);
    } finally {
      loading = false;
    }
  }
  onMount(load);

  const num = (s: string) => (s.trim() === '' ? null : Number(s));

  async function save() {
    saving = true;
    try {
      await api.recordSession({
        mode, vpn_profile_id: vpnId, public_ip_country: ipCountry || null, server_country: serverCountry || null,
        server_location: serverLocation || null, server_ip: serverIp || null, relay_pop: relayPop || null,
        ping_ms: num(ping), packet_loss: num(loss), result, notes: notes || null, played_at: new Date(playedAt).toISOString()
      });
      toasts.push('success', 'Match recorded.');
      serverCountry = serverLocation = serverIp = relayPop = ping = loss = notes = '';
      result = 'unknown';
      playedAt = localNow();
      sessions = await api.sessions();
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

  const summary = $derived({
    total: sessions.length,
    ru: sessions.filter((s) => s.result === 'russian_server').length,
    unknown: sessions.filter((s) => s.result === 'unknown').length
  });
</script>

<div class="page">
  <div class="page-header">
    <div>
      <h1>Match History</h1>
      <p>Your own record of real matches, for checking what actually happens. Fill in only what you saw in game. Leave the server location as Unknown if you could not confirm it.</p>
    </div>
  </div>

  <Panel title="Record a match">
    <form class="grid cols-4" onsubmit={(e) => { e.preventDefault(); void save(); }}>
      <label>Mode
        <select bind:value={mode}>
          <option value="premier">Premier</option><option value="competitive">Competitive</option><option value="wingman">Wingman</option>
          <option value="casual">Casual</option><option value="deathmatch">Deathmatch</option><option value="other">Other</option>
        </select>
      </label>
      <label>Date and time<input type="datetime-local" bind:value={playedAt} required /></label>
      <label>VPN profile
        <select bind:value={vpnId}><option value={null}>Direct (no VPN)</option>{#each vpns as v}<option value={v.id}>{v.name}</option>{/each}</select>
      </label>
      <label>Public IP country<input bind:value={ipCountry} maxlength="2" placeholder="e.g. RU" /></label>
      <label>Relay POP (if observed)
        <select bind:value={relayPop}><option value="">Unknown</option>{#each pops as p}<option value={p.code}>{p.code} — {p.description}</option>{/each}</select>
      </label>
      <label>Server country (confirmed only)<input bind:value={serverCountry} maxlength="2" placeholder="leave empty if unknown" /></label>
      <label>Server location<input bind:value={serverLocation} maxlength="120" placeholder="as shown in game, else empty" /></label>
      <label>Server IP (if shown)<input bind:value={serverIp} class="mono" placeholder="optional" /></label>
      <label>In-game ping (ms)<input type="number" min="0" max="10000" step="1" bind:value={ping} /></label>
      <label>Packet loss (%)<input type="number" min="0" max="100" step="0.1" bind:value={loss} /></label>
      <label>Result
        <select bind:value={result}>
          <option value="unknown">Unknown</option>
          <option value="russian_server">Russian server (confirmed, needs server country RU)</option>
          <option value="other_server">Other server</option>
          <option value="failed_to_queue">Could not queue</option>
        </select>
      </label>
      <label>Notes<input bind:value={notes} maxlength="2000" /></label>
      <div><button class="primary" type="submit" disabled={saving}>{saving ? 'Saving…' : 'Save record'}</button></div>
    </form>
    <p class="muted small" style="margin-top:10px">Legitimate sources: the scoreboard ping, CS2's network graph, and the developer console (for example the <span class="mono">status</span> command). With SDR, the console typically shows relay information, not a real server address.</p>
  </Panel>

  <Panel title="Records" subtitle="{summary.total} matches · {summary.ru} confirmed Russian · {summary.unknown} unknown">
    <AsyncState {loading} {error} empty={sessions.length === 0} emptyText="No matches recorded yet.">
      <MatchHistoryTable {sessions} vpnProfiles={vpns} ondelete={remove} />
    </AsyncState>
  </Panel>
</div>
