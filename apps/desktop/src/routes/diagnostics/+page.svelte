<script lang="ts">
  import { onMount } from 'svelte';
  import { api, errorMessage } from '$lib/services/api';
  import { app } from '$lib/stores/app.svelte';
  import type { DnsLookupResult, Hop, Measurement, MtrHop, NetInterface, PingResponse, PopView, QuickDiagnostics, RouteLookup, RouteOverview, VpnProfileView } from '$lib/types/api';
  import Panel from '$lib/components/Panel.svelte';
  import AsyncState from '$lib/components/AsyncState.svelte';
  import StatusBadge from '$lib/components/StatusBadge.svelte';
  import LatencyChart from '$lib/components/LatencyChart.svelte';
  import Metric from '$lib/components/Metric.svelte';
  import { latencyHealth, ms, pct, dateTime } from '$lib/utils/format';

  type Tool = 'ping' | 'traceroute' | 'mtr' | 'dns' | 'route';
  let target = $state('1.1.1.1');
  let targetType = $state('dns_resolver');
  let tool = $state<Tool>('ping');
  let busy = $state(false);
  let error = $state<string | null>(null);

  let pingRes = $state<PingResponse | null>(null);
  let hops = $state<Hop[] | null>(null);
  let mtrHops = $state<MtrHop[] | null>(null);
  let dnsRes = $state<DnsLookupResult | null>(null);
  let routeRes = $state<RouteLookup | null>(null);

  let quick = $state<QuickDiagnostics | null>(null);
  let quickBusy = $state(false);
  let interfaces = $state<NetInterface[]>([]);
  let routes = $state<RouteOverview | null>(null);
  let history = $state<Measurement[]>([]);
  let vpns = $state<VpnProfileView[]>([]);
  let pops = $state<PopView[]>([]);
  let sysError = $state<string | null>(null);

  async function loadSystem() {
    try {
      [interfaces, routes, vpns] = await Promise.all([api.interfaces(), api.routes(), api.vpnProfiles()]);
      pops = (await api.regions()).pops.filter((p) => p.relays.length > 0);
      sysError = null;
    } catch (e) {
      sysError = errorMessage(e);
    }
  }

  async function loadHistory() {
    try {
      history = await api.measurements(undefined, 300);
    } catch {
      history = [];
    }
  }

  onMount(() => {
    void loadSystem();
    void loadHistory();
  });

  function choose(value: string, type: string) {
    target = value;
    targetType = type;
  }

  async function run() {
    busy = true;
    error = null;
    try {
      const t = target.trim();
      if (tool === 'ping') {
        pingRes = await api.ping(t, targetType);
        await loadHistory();
      } else if (tool === 'traceroute') hops = await api.traceroute(t);
      else if (tool === 'mtr') mtrHops = await api.mtr(t);
      else if (tool === 'dns') dnsRes = await api.dnsLookup(t);
      else routeRes = await api.routeLookup(t);
    } catch (e) {
      error = errorMessage(e);
    } finally {
      busy = false;
    }
  }

  async function runQuick() {
    quickBusy = true;
    try {
      quick = await api.quickDiagnostics();
      await loadHistory();
    } catch (e) {
      error = errorMessage(e);
    } finally {
      quickBusy = false;
    }
  }

  const vpnEndpoints = $derived(
    vpns.map((v) => v.summary?.peers[0]?.endpoint_host).filter((h): h is string => !!h)
  );
  const historyTargets = $derived([...new Set(history.map((h) => h.target))]);
  let historyTarget = $state('');
  const historyPoints = $derived(
    history
      .filter((h) => h.target === (historyTarget || historyTargets[0]))
      .slice()
      .reverse()
      .map((h) => ({ at: h.measured_at, avg: h.latency_ms, loss: h.packet_loss, jitter: h.jitter_ms }))
  );
  const toolInfo: Record<Tool, string> = {
    ping: `ICMP echo × ${app.settings?.ping_count ?? 10}: latency, jitter and packet loss. Stored in history.`,
    traceroute: 'UDP traceroute (up to 30 hops). Can take up to a minute.',
    mtr: 'mtr report mode, 10 cycles: loss and latency per hop.',
    dns: 'Resolve a hostname with the system resolver.',
    route: 'Ask the kernel which interface and gateway it would use (ip route get).'
  };
</script>

<div class="page">
  <div class="page-header">
    <div>
      <h1>Network Diagnostics</h1>
      <p>Read-only measurements with system tools, run without root. Tests only run when you start them, apart from the latency monitor configured in Settings.</p>
    </div>
    <button class="primary" onclick={runQuick} disabled={quickBusy}>{quickBusy ? 'Running…' : 'Quick check (1.1.1.1, 8.8.8.8)'}</button>
  </div>

  {#if quick}
    <Panel title="Quick check" subtitle={dateTime(quick.generated_at)}>
      <div class="grid cols-3">
        {#each quick.results as r}
          <Metric label={r.label} value={ms(r.stats.avg_ms, 1)} sub="jitter {ms(r.stats.jitter_ms, 1)} · loss {pct(r.stats.packet_loss_pct)} · via {r.egress_interface ?? '?'}">
            {#snippet extra()}<StatusBadge level={latencyHealth(r.stats)} />{/snippet}
          </Metric>
        {/each}
        <Metric label="Internet route" value={quick.route_to_internet?.device ?? '—'} sub={quick.route_to_internet?.gateway ? `gateway ${quick.route_to_internet.gateway}` : null} />
      </div>
    </Panel>
  {/if}

  <Panel title="Run a test">
    <div class="tools">
      <div class="row" role="tablist" aria-label="Diagnostic tool">
        {#each ['ping', 'traceroute', 'mtr', 'dns', 'route'] as t}
          <button role="tab" aria-selected={tool === t} class:primary={tool === t} onclick={() => (tool = t as Tool)}>{t === 'dns' ? 'DNS lookup' : t === 'route' ? 'Route lookup' : t}</button>
        {/each}
      </div>
      <p class="muted small">{toolInfo[tool]}</p>
      <div class="row presets">
        <span class="muted small">Targets:</span>
        <button class="small" onclick={() => choose('1.1.1.1', 'dns_resolver')}>1.1.1.1</button>
        <button class="small" onclick={() => choose('8.8.8.8', 'dns_resolver')}>8.8.8.8</button>
        {#each vpnEndpoints as h}<button class="small" onclick={() => choose(h, 'vpn_endpoint')}>VPN {h}</button>{/each}
        {#if pops.length}
          <select aria-label="Verified Steam relay" onchange={(e) => { const v = (e.currentTarget as HTMLSelectElement).value; if (v) choose(v, 'sdr_relay'); }}>
            <option value="">Valve relay (from SDR config)…</option>
            {#each pops as p}<option value={p.relays[0]?.address}>{p.code} — {p.description}</option>{/each}
          </select>
        {/if}
      </div>
      <form class="row" onsubmit={(e) => { e.preventDefault(); void run(); }}>
        <label style="flex:1">{tool === 'dns' ? 'Hostname' : 'IP address or hostname'}
          <input bind:value={target} oninput={() => (targetType = 'custom')} spellcheck="false" autocomplete="off" />
        </label>
        <button class="primary" type="submit" disabled={busy || !target.trim()} style="align-self:flex-end">{busy ? 'Running…' : 'Run'}</button>
      </form>
    </div>

    <AsyncState loading={busy} {error}>
      {#if tool === 'ping' && pingRes}
        <div class="grid cols-4 result">
          <Metric label="Target" value={pingRes.resolved} sub="{pingRes.input !== pingRes.resolved ? pingRes.input + ' · ' : ''}via {pingRes.egress_interface ?? '?'}{pingRes.pop_code ? ` · Valve POP ${pingRes.pop_code}` : ''}" />
          <Metric label="Latency" value={ms(pingRes.result.stats.avg_ms, 1)} sub="min {ms(pingRes.result.stats.min_ms, 1)} · max {ms(pingRes.result.stats.max_ms, 1)}" />
          <Metric label="Jitter" value={ms(pingRes.result.stats.jitter_ms, 1)} />
          <Metric label="Packet loss" value={pct(pingRes.result.stats.packet_loss_pct)} sub="{pingRes.result.stats.received}/{pingRes.result.stats.sent} replies">
            {#snippet extra()}<StatusBadge level={latencyHealth(pingRes!.result.stats)} />{/snippet}
          </Metric>
        </div>
        <p class="muted small mono">replies: {pingRes.result.samples_ms.map((v) => v.toFixed(1)).join(', ') || 'none'}</p>
      {:else if tool === 'traceroute' && hops}
        <table class="result"><thead><tr><th class="num">Hop</th><th>Address</th><th>RTTs</th></tr></thead>
          <tbody>{#each hops as h}<tr><td class="num">{h.ttl}</td><td class="mono">{h.address ?? '* (no reply)'}</td><td class="mono">{h.rtts_ms.map((v) => `${v.toFixed(1)} ms`).join('  ') || '—'}</td></tr>{/each}</tbody>
        </table>
      {:else if tool === 'mtr' && mtrHops}
        <table class="result"><thead><tr><th class="num">Hop</th><th>Host</th><th class="num">Loss</th><th class="num">Sent</th><th class="num">Avg</th><th class="num">Best</th><th class="num">Worst</th><th class="num">StDev</th></tr></thead>
          <tbody>{#each mtrHops as h}<tr><td class="num">{h.hop}</td><td class="mono">{h.host ?? '???'}</td><td class="num">{pct(h.loss_pct, 1)}</td><td class="num">{h.sent}</td><td class="num">{ms(h.avg_ms, 1)}</td><td class="num">{ms(h.best_ms, 1)}</td><td class="num">{ms(h.worst_ms, 1)}</td><td class="num">{h.stdev_ms.toFixed(1)}</td></tr>{/each}</tbody>
        </table>
      {:else if tool === 'dns' && dnsRes}
        <div class="result">
          <Metric label={dnsRes.host} value={dnsRes.addresses.join(', ') || 'no addresses'} sub="resolver: {dnsRes.dns.source === 'systemd_resolved' ? 'systemd-resolved' : '/etc/resolv.conf'} ({dnsRes.dns.servers.map((s) => s.address).join(', ')})" />
        </div>
      {:else if tool === 'route' && routeRes}
        <div class="grid cols-3 result">
          <Metric label="Destination" value={routeRes.destination} />
          <Metric label="Interface" value={routeRes.device ?? '—'} />
          <Metric label="Gateway / source" value={routeRes.gateway ?? 'directly connected'} sub={routeRes.source ? `source ${routeRes.source}` : null} />
        </div>
      {/if}
    </AsyncState>
  </Panel>

  <Panel title="Measurement history" subtitle="Stored locally in SQLite">
    {#snippet actions()}
      {#if historyTargets.length}
        <select bind:value={historyTarget} aria-label="History target">
          {#each historyTargets as t}<option value={t}>{t}</option>{/each}
        </select>
      {/if}
    {/snippet}
    <LatencyChart title="Average latency to {historyTarget || historyTargets[0] || '—'} (ms)" points={historyPoints} emptyText="Run a ping test to build history." />
  </Panel>

  <AsyncState error={sysError} />
  <div class="grid cols-2">
    <Panel title="Network interfaces">
      <div class="scroll-x"><table>
        <thead><tr><th>Name</th><th>Kind</th><th>State</th><th>Addresses</th><th class="num">MTU</th></tr></thead>
        <tbody>
          {#each interfaces as i}
            <tr><td class="mono">{i.name}</td><td>{i.kind === 'wire_guard' ? 'WireGuard' : i.kind}</td>
              <td><StatusBadge level={i.up && i.lower_up ? 'good' : 'unknown'} label={i.up && i.lower_up ? 'up' : i.operstate.toLowerCase()} /></td>
              <td class="mono small">{i.addresses.map((a) => `${a.address}/${a.prefix_len}`).join(', ') || '—'}</td><td class="num">{i.mtu ?? '—'}</td></tr>
          {/each}
        </tbody>
      </table></div>
    </Panel>
    <Panel title="Routing (IPv4)">
      {#if routes}
        <h3>Default routes</h3>
        <table><tbody>{#each routes.default_routes as r}<tr><td class="mono">{r.destination}</td><td class="mono">via {r.gateway ?? '—'} dev {r.device ?? '?'}</td><td class="num">metric {r.metric ?? '—'}</td></tr>{/each}</tbody></table>
        <h3 style="margin-top:12px">Policy rules</h3>
        <table><tbody>{#each routes.rules as r}<tr><td class="num">{r.priority ?? ''}</td><td class="mono small">{r.summary}</td></tr>{/each}</tbody></table>
        <h3 style="margin-top:12px">Main table</h3>
        <div class="scroll-x" style="max-height:220px;overflow:auto"><table><tbody>{#each routes.main_table as r}<tr><td class="mono small">{r.destination}</td><td class="mono small">{r.gateway ? `via ${r.gateway} ` : ''}dev {r.device ?? '?'}</td></tr>{/each}</tbody></table></div>
      {/if}
    </Panel>
  </div>
  {#if app.status}
    <Panel title="DNS configuration">
      <p>Source: {app.status.dns.source === 'systemd_resolved' ? 'systemd-resolved' : '/etc/resolv.conf'}{app.status.dns.uses_resolved_stub ? ' (stub resolver)' : ''}</p>
      <p class="mono">{app.status.dns.servers.map((s) => s.address + (s.link ? ` (${s.link})` : '')).join(', ') || 'no servers'}</p>
      {#if app.status.dns.search.length}<p class="muted small">search: {app.status.dns.search.join(' ')}</p>{/if}
    </Panel>
  {/if}
</div>

<style>
  .tools { display: flex; flex-direction: column; gap: 10px; margin-bottom: 12px; }
  .presets { gap: 6px; }
  .small { font-size: 12px; min-height: 28px; padding: 3px 10px; }
  .result { margin-top: 8px; }
</style>
