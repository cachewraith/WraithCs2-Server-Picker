<script lang="ts">
  // Renders a matchmaking report. Each question is answered separately so
  // public-IP country, relay location and server location are never mixed.
  import type { MatchmakingReport } from '$lib/types/api';
  import StatusBadge from './StatusBadge.svelte';
  import ConfidenceBadge from './ConfidenceBadge.svelte';
  import PopLatencyTable from './PopLatencyTable.svelte';
  import { dateTime, ms, pct } from '$lib/utils/format';
  let { report }: { report: MatchmakingReport } = $props();
  const a = $derived(report.answers);
  const verdictLevel = $derived(
    ({ appears_suitable: 'good', not_suitable: 'critical', inconclusive: 'warning', informational: 'info' } as const)[report.verdict.level]
  );
  const verdictLabel = $derived(
    ({ appears_suitable: 'Appears suitable', not_suitable: 'Not suitable', inconclusive: 'Inconclusive', informational: 'Informational' } as const)[report.verdict.level]
  );
  const yesNo = (v: boolean | null) => (v === null ? 'Unknown' : v ? 'Yes' : 'No');
</script>

<div class="report">
  <div class="verdict">
    <div class="row"><StatusBadge level={verdictLevel} label={verdictLabel} /><span class="muted small">{report.profile.name} · {dateTime(report.generated_at)}</span></div>
    <p class="summary">{report.verdict.summary}</p>
    {#if report.verdict.reasons.length}
      <ul>{#each report.verdict.reasons as r}<li>{r}</li>{/each}</ul>
    {/if}
  </div>

  <div class="grid cols-2">
    <div>
      <h3>Answers</h3>
      <table class="qa">
        <tbody>
          <tr><th>1. Public IP country</th><td>{a.public_ip ? `${a.public_ip.country_name ?? a.public_ip.country_code ?? 'Unknown'} · ${a.public_ip.ip}` : 'Unknown'} {#if a.public_ip}<ConfidenceBadge value="estimated" title="IP geolocation via {a.public_ip.provider}" />{/if}</td></tr>
          <tr><th>2. VPN connected</th><td>{a.vpn_connected === null ? 'Not used by this profile' : yesNo(a.vpn_connected)}{a.vpn_interface ? ` (${a.vpn_interface})` : ''}</td></tr>
          <tr><th>3. Exit in {report.target_country ?? 'target'}</th><td>{yesNo(a.exit_in_target_country)} {#if a.exit_in_target_country !== null}<ConfidenceBadge value="estimated" />{/if}</td></tr>
          <tr><th>4. Data centers (Valve SDR)</th><td>{a.sdr_pops_with_relays} POPs with relays, revision {a.sdr_revision ?? '?'}{report.target_country ? `; in ${report.target_country}: ${a.target_country_has_pops ? 'yes' : 'none listed'}` : ''}</td></tr>
          <tr><th>5. Latency per data center</th><td>Measured by this app (ICMP), below. CS2's in-game values are not readable externally.</td></tr>
          <tr><th>6. Relay path</th><td>Relay traffic leaves via <span class="mono">{a.relay_egress_interface ?? '?'}</span>. {a.relay_usage_note}</td></tr>
          <tr><th>7. Game server location</th><td>{a.game_server_location}</td></tr>
          <tr><th>8. In-game latency</th><td>{a.in_game_latency}</td></tr>
          <tr><th>9. Routed through {report.target_country ?? 'target'}</th><td>{a.routed_through_target === null ? 'Not applicable (no VPN)' : yesNo(a.routed_through_target)}</td></tr>
        </tbody>
      </table>
    </div>
    <div>
      <h3>Checks</h3>
      <ol class="steps">
        {#each report.steps as s}
          <li><StatusBadge level={s.status} label={s.title} /><span class="detail">{s.detail}</span></li>
        {/each}
      </ol>
      {#if report.baseline.length}
        <h3 style="margin-top:12px">Baseline</h3>
        <table>
          <thead><tr><th>Target</th><th>Via</th><th class="num">Avg</th><th class="num">Jitter</th><th class="num">Loss</th></tr></thead>
          <tbody>
            {#each report.baseline as b}
              <tr><td>{b.label}</td><td class="mono">{b.egress_interface ?? '?'}</td><td class="num">{ms(b.stats.avg_ms, 1)}</td><td class="num">{ms(b.stats.jitter_ms, 1)}</td><td class="num">{pct(b.stats.packet_loss_pct)}</td></tr>
            {/each}
          </tbody>
        </table>
      {/if}
    </div>
  </div>

  {#if a.pop_latencies.length}
    <div>
      <h3>Valve POP latency from this connection</h3>
      <PopLatencyTable rows={a.pop_latencies} showDistance={!!report.target_country} />
    </div>
  {/if}

  <p class="note">{report.disclaimer}</p>
</div>

<style>
  .report { display: flex; flex-direction: column; gap: var(--space-5); }
  .verdict { display: flex; flex-direction: column; gap: 8px; padding: var(--space-4); background: var(--surface-2); border-radius: 8px; border: 1px solid var(--border); }
  .summary { font-size: 15px; }
  ul { margin: 0; padding-left: 20px; color: var(--text-2); }
  .qa th { width: 38%; color: var(--text-2); font-size: 12.5px; white-space: normal; vertical-align: top; }
  .steps { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 8px; }
  .steps li { display: flex; flex-direction: column; gap: 2px; align-items: flex-start; }
  .detail { color: var(--text-2); font-size: 12.5px; padding-left: 4px; overflow-wrap: anywhere; }
</style>
