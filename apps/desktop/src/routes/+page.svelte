<script lang="ts">
  import { onMount } from 'svelte';
  import { app } from '$lib/stores/app.svelte';
  import { api, errorMessage } from '$lib/services/api';
  import type { DiagnosticReportRow, RegionProfile } from '$lib/types/api';
  import Panel from '$lib/components/Panel.svelte';
  import Metric from '$lib/components/Metric.svelte';
  import PingMonitor from '$lib/components/PingMonitor.svelte';
  import StatusBadge from '$lib/components/StatusBadge.svelte';
  import ConfidenceBadge from '$lib/components/ConfidenceBadge.svelte';
  import AsyncState from '$lib/components/AsyncState.svelte';
  import { dateTime, relative } from '$lib/utils/format';

  let lastReport = $state<DiagnosticReportRow | null>(null);
  let profiles = $state<RegionProfile[]>([]);
  let loadError = $state<string | null>(null);

  onMount(async () => {
    try {
      [lastReport, profiles] = await Promise.all([api.latestReport(), api.regionProfiles()]);
    } catch (e) {
      loadError = errorMessage(e);
    }
  });

  const st = $derived(app.status);
  const ip = $derived(app.publicIp?.info ?? null);
  const active = $derived(profiles.find((p) => p.id === app.settings?.active_profile_id) ?? null);
  const defaultRoute = $derived(st?.default_routes.find((r) => r.destination === 'default') ?? null);
  const iface = $derived(st?.interfaces.find((i) => i.name === st?.internet_interface) ?? null);
</script>

<div class="page">
  <div class="page-header">
    <div>
      <h1>Dashboard</h1>
      <p>Live state of this machine's network path. Every value comes from a local measurement or a named external source.</p>
    </div>
  </div>

  {#if app.info?.helper.problem}
    <div class="note">Privileged actions (VPN connect, firewall) are unavailable: {app.info.helper.problem}</div>
  {/if}
  {#if app.info?.settings_warning}<div class="note">{app.info.settings_warning}</div>{/if}
  <AsyncState error={app.statusError ?? loadError} />

  <div class="grid cols-4">
    <Panel title="Public IP">
      {#snippet actions()}
        <button class="ghost small" onclick={() => app.refreshPublicIp(true)} disabled={app.publicIpLoading}>Check</button>
      {/snippet}
      {#if app.publicIpLoading && !ip}
        <AsyncState loading />
      {:else if ip}
        <Metric label="Address" value={ip.ip} sub="checked {relative(app.publicIp?.fetched_at)} via {ip.provider}" />
      {:else}
        <AsyncState error={app.publicIpError} empty={!app.publicIpError} emptyText="Not checked yet. Press Check (contacts the geolocation provider set in Settings)." />
      {/if}
    </Panel>
    <Panel title="Public IP country">
      {#if ip}
        <Metric label="Detected country" value={ip.country_name ?? ip.country_code ?? 'Unknown'} sub={ip.isp ? `ISP: ${ip.isp}${ip.asn ? ` (${ip.asn})` : ''}` : 'ISP not reported'}>
          {#snippet extra()}<ConfidenceBadge value="estimated" title="IP geolocation is an estimate from {ip.provider}" />{/snippet}
        </Metric>
      {:else}
        <Metric label="Detected country" value="—" sub="requires a public IP check" />
      {/if}
    </Panel>
    <Panel title="VPN">
      {#if st}
        <Metric label="Status" value={st.vpn_full_tunnel ? `Tunnel ${st.vpn_full_tunnel}` : 'Not connected'} sub={st.wireguard.length ? `WireGuard interfaces: ${st.wireguard.map((w) => w.name).join(', ')}` : 'No WireGuard interfaces'}>
          {#snippet extra()}<StatusBadge level={st.vpn_full_tunnel ? 'good' : 'unknown'} label={st.vpn_full_tunnel ? 'Internet via VPN' : 'Direct connection'} />{/snippet}
        </Metric>
      {:else}<AsyncState loading />{/if}
    </Panel>
    <Panel title="Game processes">
      {#if st}
        <div class="row" style="flex-direction:column;align-items:flex-start">
          <StatusBadge level={st.processes.steam_pids.length ? 'good' : 'unknown'} label={st.processes.steam_pids.length ? `Steam running (pid ${st.processes.steam_pids[0]})` : 'Steam not running'} />
          <StatusBadge level={st.processes.cs2_pids.length ? 'good' : 'unknown'} label={st.processes.cs2_pids.length ? `CS2 running (pid ${st.processes.cs2_pids[0]})` : 'CS2 not running'} />
          <span class="muted small">Detected by process name only; the game is never inspected.</span>
        </div>
      {:else}<AsyncState loading />{/if}
    </Panel>
  </div>

  <div class="grid cols-3">
    <Panel title="Network interface">
      {#if st}
        <Metric label="Internet traffic leaves via" value={st.internet_interface ?? 'unknown'} sub={iface ? `${iface.kind.replace('_', '')} · ${iface.addresses.filter((a) => a.scope === 'global').map((a) => `${a.address}/${a.prefix_len}`).join(', ') || 'no global address'}` : null} />
      {/if}
    </Panel>
    <Panel title="Default route">
      {#if st}
        <Metric label="Gateway" value={defaultRoute?.gateway ?? st.internet_gateway ?? '—'} sub={defaultRoute ? `dev ${defaultRoute.device ?? '?'} · ${defaultRoute.protocol ?? 'static'} · metric ${defaultRoute.metric ?? '—'}` : 'no default route in the main table'} />
      {/if}
    </Panel>
    <Panel title="Matchmaking profile">
      <Metric label="Selected profile" value={active?.name ?? 'None selected'} sub={lastReport ? `Last diagnostics: ${lastReport.kind} · ${dateTime(lastReport.created_at)}` : 'No diagnostics run yet'} />
    </Panel>
  </div>

  <Panel title="Latency monitor" subtitle="Background ICMP probe every {app.settings?.monitor_interval_secs ?? '—'} s (configurable in Settings)">
    <PingMonitor />
  </Panel>

  <Panel title="What is known about where you play" subtitle="These are four different things. Only the first can be checked from outside the game.">
    <div class="grid cols-4">
      <Metric label="Public IP country" value={ip ? (ip.country_code ?? 'Unknown') : 'Not checked'} sub="IP geolocation estimate" />
      <Metric label="Steam relay location" value="Not observed" sub="Enable relay observation on the Firewall page to see which Valve POPs receive traffic" />
      <Metric label="Actual game-server location" value="Unknown" sub="Steam Datagram Relay hides the server address. Record what the in-game console shows in Match History." />
      <Metric label="Matchmaking region preference" value={active?.country_code ?? app.settings?.target_country ?? '—'} sub="A preference you set here. CS2 has no region selector; Valve's matchmaker decides." />
    </div>
  </Panel>
</div>
