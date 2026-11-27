<script lang="ts">
  import { onMount } from 'svelte';
  import { api, errorMessage } from '$lib/services/api';
  import { app } from '$lib/stores/app.svelte';
  import type { DnsLookupResult, Hop, Measurement, MtrHop, NetInterface, PingResponse, PopView, QuickDiagnostics, RouteLookup, RouteOverview } from '$lib/types/api';
  import PageHeader from '$lib/components/PageHeader.svelte';
  import Section from '$lib/components/Section.svelte';
  import AsyncState from '$lib/components/AsyncState.svelte';
  import StatusBadge from '$lib/components/StatusBadge.svelte';
  import LatencyChart from '$lib/components/LatencyChart.svelte';
  import Readout from '$lib/components/Readout.svelte';
  import { latencyHealth, ms, pct, relative } from '$lib/utils/format';

  type Tool = 'ping' | 'traceroute' | 'mtr' | 'dns' | 'route';
  const tools: { id: Tool; label: string; info: string }[] = [
    { id: 'ping', label: 'Ping', info: 'Latency, jitter and packet loss. Saved to history.' },
    { id: 'traceroute', label: 'Traceroute', info: 'Every hop to the target. Can take up to a minute.' },
    { id: 'mtr', label: 'MTR', info: 'Loss and latency per hop over 10 cycles.' },
    { id: 'dns', label: 'DNS lookup', info: 'Resolve a hostname with your system resolver.' },
    { id: 'route', label: 'Route', info: 'Which interface and gateway the kernel would use.' }
  ];
  let tool = $state<Tool>('ping');
  let target = $state('1.1.1.1');
  let targetType = $state('dns_resolver');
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
  let pops = $state<PopView[]>([]);
  let historyTarget = $state('');

  async function loadHistory() {
    history = await api.measurements(undefined, 400).catch(() => []);
  }
  onMount(async () => {
    void loadHistory();
    const [i, r, g] = await Promise.allSettled([api.interfaces(), api.routes(), api.regions()]);
    if (i.status === 'fulfilled') interfaces = i.value;
    if (r.status === 'fulfilled') routes = r.value;
    if (g.status === 'fulfilled') pops = g.value.pops.filter((p) => p.relays.length > 0);
  });

  function choose(value: string, type: string) {
    target = value;
    targetType = type;
  }

  async function run() {
    busy = true;
    error = null;
    const t = target.trim();
    try {
      if (tool === 'ping') {
        pingRes = await api.ping(t, targetType);
        historyTarget = pingRes.resolved;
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

  const vpnEndpoints = $derived(app.vpnProfiles.map((v) => v.summary?.peers[0]?.endpoint_host).filter((h): h is string => !!h));
  const historyTargets = $derived([...new Set(history.map((h) => h.target))]);
  const shownTarget = $derived(historyTarget || historyTargets[0] || '');
  const historyPoints = $derived(
    history.filter((h) => h.target === shownTarget).slice().reverse().map((h) => ({ at: h.measured_at, avg: h.latency_ms, loss: h.packet_loss, jitter: h.jitter_ms }))
  );
  const fmt = (v: number | null | undefined, d = 1) => (v === null || v === undefined ? '—' : v.toFixed(d));
</script>

<div class="page">
  <PageHeader title="Diagnostics" description="Measurements with your system's own tools, without root. Tests only run when you start them, apart from the latency monitor.">
    {#snippet actions()}<button onclick={runQuick} disabled={quickBusy}>{quickBusy ? 'Running…' : 'Quick check'}</button>{/snippet}
  </PageHeader>

  {#if quick}
    <Section label="Quick check · {relative(quick.generated_at)}">
      <div class="quick">
        {#each quick.results as r}
          <Readout label={r.label} value={fmt(r.stats.avg_ms)} unit="ms" sub="jitter {ms(r.stats.jitter_ms, 1)} · loss {pct(r.stats.packet_loss_pct)} · via {r.egress_interface ?? '?'}">
            {#snippet extra()}<StatusBadge level={latencyHealth(r.stats)} quiet />{/snippet}
          </Readout>
        {/each}
        <Readout label="Internet route" value={quick.route_to_internet?.device ?? '—'} sub={quick.route_to_internet?.gateway ? `gateway ${quick.route_to_internet.gateway}` : null} />
      </div>
    </Section>
  {/if}

  <Section label="Run a test">
    <div class="tester">
      <div class="seg" role="tablist" aria-label="Tool">
        {#each tools as t}<button role="tab" aria-selected={tool === t.id} class:sel={tool === t.id} onclick={() => (tool = t.id)}>{t.label}</button>{/each}
      </div>
      <form class="target" onsubmit={(e) => { e.preventDefault(); void run(); }}>
        <input bind:value={target} oninput={() => (targetType = 'custom')} spellcheck="false" autocomplete="off" class="mono" aria-label={tool === 'dns' ? 'Hostname' : 'IP address or hostname'} placeholder={tool === 'dns' ? 'hostname' : 'IP address or hostname'} />
        <button class="primary" type="submit" disabled={busy || !target.trim()}>{busy ? 'Running…' : 'Run'}</button>
      </form>
      <div class="chips">
        <span class="muted small">Try</span>
        <button class="chip" onclick={() => choose('1.1.1.1', 'dns_resolver')}>1.1.1.1</button>
        <button class="chip" onclick={() => choose('8.8.8.8', 'dns_resolver')}>8.8.8.8</button>
        {#each vpnEndpoints as h}<button class="chip" onclick={() => choose(h, 'vpn_endpoint')}>VPN {h}</button>{/each}
        {#if pops.length}
          <select class="chip-select" aria-label="Valve relay" onchange={(e) => { const v = (e.currentTarget as HTMLSelectElement).value; if (v) choose(v, 'sdr_relay'); }}>
            <option value="">Valve relay…</option>
            {#each pops as p}<option value={p.relays[0]?.address}>{p.code} · {p.description}</option>{/each}
          </select>
        {/if}
        <span class="muted small info">{tools.find((t) => t.id === tool)?.info}</span>
      </div>
    </div>

    <div class="out">
      <AsyncState loading={busy} {error}>
        {#if tool === 'ping' && pingRes}
          <div class="pingout">
            <Readout size="lg" label="Latency" value={fmt(pingRes.result.stats.avg_ms)} unit="ms" sub="min {ms(pingRes.result.stats.min_ms, 1)} · max {ms(pingRes.result.stats.max_ms, 1)}" />
            <Readout size="lg" label="Jitter" value={fmt(pingRes.result.stats.jitter_ms)} unit="ms" />
            <Readout size="lg" label="Loss" value={fmt(pingRes.result.stats.packet_loss_pct, 0)} unit="%" sub="{pingRes.result.stats.received}/{pingRes.result.stats.sent} replies" />
            <Readout label="Target" value={pingRes.resolved} sub="via {pingRes.egress_interface ?? '?'}{pingRes.pop_code ? ` · Valve POP ${pingRes.pop_code}` : ''}">
              {#snippet extra()}<StatusBadge level={latencyHealth(pingRes!.result.stats)} quiet />{/snippet}
            </Readout>
          </div>
          <p class="mono muted small samples">{pingRes.result.samples_ms.map((v) => v.toFixed(1)).join('  ') || 'no replies'}</p>
        {:else if tool === 'traceroute' && hops}
          <table><thead><tr><th class="r">Hop</th><th>Address</th><th>Round trips</th></tr></thead>
            <tbody>{#each hops as h}<tr class="hover"><td class="r">{h.ttl}</td><td class="mono">{h.address ?? '* no reply'}</td><td class="mono dim">{h.rtts_ms.map((v) => `${v.toFixed(1)} ms`).join('   ') || '—'}</td></tr>{/each}</tbody>
          </table>
        {:else if tool === 'mtr' && mtrHops}
          <table><thead><tr><th class="r">Hop</th><th>Host</th><th class="r">Loss</th><th class="r">Avg</th><th class="r">Best</th><th class="r">Worst</th><th class="r">StDev</th></tr></thead>
            <tbody>{#each mtrHops as h}<tr class="hover"><td class="r">{h.hop}</td><td class="mono">{h.host ?? '???'}</td><td class="r">{pct(h.loss_pct, 1)}</td><td class="r">{ms(h.avg_ms, 1)}</td><td class="r">{ms(h.best_ms, 1)}</td><td class="r">{ms(h.worst_ms, 1)}</td><td class="r">{h.stdev_ms.toFixed(1)}</td></tr>{/each}</tbody>
          </table>
        {:else if tool === 'dns' && dnsRes}
          <Readout label={dnsRes.host} value={dnsRes.addresses.join(', ') || 'no addresses'} size="sm" sub="resolver: {dnsRes.dns.source === 'systemd_resolved' ? 'systemd-resolved' : '/etc/resolv.conf'} · {dnsRes.dns.servers.map((s) => s.address).join(', ')}" />
        {:else if tool === 'route' && routeRes}
          <div class="grid g3">
            <Readout size="sm" label="Destination" value={routeRes.destination} />
            <Readout size="sm" label="Interface" value={routeRes.device ?? '—'} />
            <Readout size="sm" label="Gateway" value={routeRes.gateway ?? 'directly connected'} sub={routeRes.source ? `source ${routeRes.source}` : null} />
          </div>
        {:else}
          <p class="muted small">Results appear here.</p>
        {/if}
      </AsyncState>
    </div>
  </Section>

  <Section label="History" description="Every ping is stored locally.">
    {#snippet actions()}
      {#if historyTargets.length}
        <select class="hsel" value={shownTarget} onchange={(e) => (historyTarget = (e.currentTarget as HTMLSelectElement).value)} aria-label="History target">
          {#each historyTargets as t}<option value={t}>{t}</option>{/each}
        </select>
      {/if}
    {/snippet}
    <LatencyChart title="Average round trip to {shownTarget || '—'}, ms" points={historyPoints} emptyText="Run a ping to start building history." />
  </Section>

  <Section label="System details">
    <div class="stack">
      <details>
        <summary>Network interfaces ({interfaces.length})</summary>
        <table class="det"><thead><tr><th>Name</th><th>Kind</th><th>State</th><th>Addresses</th><th class="r">MTU</th></tr></thead>
          <tbody>
            {#each interfaces as i}
              <tr><td class="mono">{i.name}</td><td class="dim">{i.kind === 'wire_guard' ? 'WireGuard' : i.kind}</td><td><StatusBadge level={i.up && i.lower_up ? 'good' : 'unknown'} label={i.up && i.lower_up ? 'up' : i.operstate.toLowerCase()} quiet /></td><td class="mono small dim">{i.addresses.map((a) => `${a.address}/${a.prefix_len}`).join(', ') || '—'}</td><td class="r">{i.mtu ?? '—'}</td></tr>
            {/each}
          </tbody>
        </table>
      </details>
      <details>
        <summary>Routes and policy rules</summary>
        {#if routes}
          <table class="det"><tbody>
            {#each routes.default_routes as r}<tr><td class="mono">default</td><td class="mono dim">via {r.gateway ?? '—'} dev {r.device ?? '?'}</td><td class="r">metric {r.metric ?? '—'}</td></tr>{/each}
            {#each routes.rules as r}<tr><td class="mono">rule {r.priority ?? ''}</td><td class="mono dim" colspan="2">{r.summary}</td></tr>{/each}
            {#each routes.main_table.filter((r) => r.destination !== 'default') as r}<tr><td class="mono">{r.destination}</td><td class="mono dim" colspan="2">{r.gateway ? `via ${r.gateway} ` : ''}dev {r.device ?? '?'}</td></tr>{/each}
          </tbody></table>
        {/if}
      </details>
      <details>
        <summary>DNS configuration</summary>
        {#if app.status}
          <p class="det-p">{app.status.dns.source === 'systemd_resolved' ? 'systemd-resolved' : '/etc/resolv.conf'}{app.status.dns.uses_resolved_stub ? ' (stub)' : ''}: <span class="mono">{app.status.dns.servers.map((s) => s.address + (s.link ? ` (${s.link})` : '')).join(', ') || 'none'}</span></p>
        {/if}
      </details>
    </div>
  </Section>
</div>

<style>
  .quick { display: grid; grid-template-columns: repeat(auto-fit, minmax(200px, 1fr)); gap: var(--s5); }
  .tester { display: flex; flex-direction: column; gap: var(--s3); }
  .seg { display: inline-flex; align-self: flex-start; border: 1px solid var(--line-strong); border-radius: var(--r); padding: 2px; gap: 2px; }
  .seg button { border: none; height: 28px; color: var(--ink-2); }
  .seg button.sel { background: var(--raise-2); color: var(--ink-1); }
  .target { display: flex; gap: 8px; max-width: 640px; }
  .target input { height: 36px; font-size: 13.5px; }
  .target button { height: 36px; padding: 0 18px; }
  .chips { display: flex; align-items: center; gap: 6px; flex-wrap: wrap; }
  .chip { height: 26px; font-size: 12px; font-family: var(--font-mono); border-color: var(--line); color: var(--ink-2); }
  .chip-select { width: auto; height: 26px; font-size: 12px; border-color: var(--line); color: var(--ink-2); }
  .info { margin-left: 8px; }
  .out { margin-top: var(--s5); padding-top: var(--s5); border-top: 1px solid var(--line); }
  .pingout { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)) minmax(0, 1.2fr); gap: var(--s5); }
  .pingout > :global(*:not(:first-child)) { border-left: 1px solid var(--line); padding-left: var(--s5); }
  .samples { margin-top: var(--s4); }
  .hsel { width: 200px; height: 30px; }
  .det { margin-top: 10px; }
  .det-p { margin-top: 10px; font-size: 12.5px; color: var(--ink-2); }
</style>
