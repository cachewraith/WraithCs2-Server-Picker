<script lang="ts">
  // A matchmaking report. Each question is answered separately so public-IP
  // country, relay location and server location are never mixed.
  import type { MatchmakingReport } from '$lib/types/api';
  import StatusBadge from './StatusBadge.svelte';
  import ConfidenceBadge from './ConfidenceBadge.svelte';
  import PopLatencyTable from './PopLatencyTable.svelte';
  import { dateTime, ms, pct } from '$lib/utils/format';
  let { report }: { report: MatchmakingReport } = $props();
  const a = $derived(report.answers);
  const v = $derived(
    ({
      appears_suitable: { level: 'good', label: 'Appears suitable', tone: 'good' },
      not_suitable: { level: 'critical', label: 'Not suitable', tone: 'bad' },
      inconclusive: { level: 'warning', label: 'Inconclusive', tone: 'warn' },
      informational: { level: 'info', label: 'Measurement only', tone: 'info' }
    } as const)[report.verdict.level]
  );
  const yn = (x: boolean | null) => (x === null ? 'Unknown' : x ? 'Yes' : 'No');
  const target = $derived(report.target_country ?? 'target');
  const passed = $derived(report.steps.filter((s) => s.status === 'pass').length);
</script>

<div class="rep">
  <div class="verdict {v.tone}">
    <div class="spread">
      <StatusBadge level={v.level} label={v.label} />
      <span class="muted small">{report.profile.name} · {dateTime(report.generated_at)}</span>
    </div>
    <p class="summary">{report.verdict.summary}</p>
    {#if report.verdict.reasons.length}<ul>{#each report.verdict.reasons as r}<li>{r}</li>{/each}</ul>{/if}
  </div>

  <div class="cols">
    <div class="stack">
      <span class="eyebrow">Nine questions</span>
      <dl class="qa">
        <dt>Public IP country</dt>
        <dd>{a.public_ip ? `${a.public_ip.country_name ?? a.public_ip.country_code ?? 'Unknown'}` : 'Unknown'} {#if a.public_ip}<span class="mono muted small">{a.public_ip.ip}</span> <ConfidenceBadge value="estimated" title="IP geolocation via {a.public_ip.provider}" />{/if}</dd>
        <dt>VPN connected</dt>
        <dd>{a.vpn_connected === null ? 'Not used by this profile' : yn(a.vpn_connected)}{a.vpn_interface ? ` · ${a.vpn_interface}` : ''}</dd>
        <dt>Exit in {target}</dt>
        <dd>{yn(a.exit_in_target_country)} {#if a.exit_in_target_country !== null}<ConfidenceBadge value="estimated" />{/if}</dd>
        <dt>Valve data centers</dt>
        <dd>{a.sdr_pops_with_relays} POPs with relays · revision {a.sdr_revision ?? '?'}{report.target_country ? ` · in ${target}: ${a.target_country_has_pops ? 'yes' : 'none'}` : ''}</dd>
        <dt>Latency per data center</dt>
        <dd>Measured by this app, see table. CS2's own values are not readable from outside the game.</dd>
        <dt>Relay path</dt>
        <dd>via <span class="mono">{a.relay_egress_interface ?? '?'}</span>. {a.relay_usage_note}</dd>
        <dt>Game server location</dt>
        <dd>{a.game_server_location}</dd>
        <dt>In-game latency</dt>
        <dd>{a.in_game_latency}</dd>
        <dt>Routed through {target}</dt>
        <dd>{a.routed_through_target === null ? 'Not applicable without a VPN' : yn(a.routed_through_target)}</dd>
      </dl>
    </div>
    <div class="stack">
      <span class="eyebrow">Checks · {passed}/{report.steps.length} passed</span>
      <ol class="steps">
        {#each report.steps as s}
          <li><StatusBadge level={s.status} label={s.title} /><span class="detail">{s.detail}</span></li>
        {/each}
      </ol>
      {#if report.baseline.length}
        <span class="eyebrow" style="margin-top:8px">Baseline</span>
        <table>
          <tbody>
            {#each report.baseline as b}
              <tr><td>{b.label}</td><td class="mono muted small">{b.egress_interface ?? '?'}</td><td class="r">{ms(b.stats.avg_ms, 1)}</td><td class="r">{pct(b.stats.packet_loss_pct)}</td></tr>
            {/each}
          </tbody>
        </table>
      {/if}
    </div>
  </div>

  {#if a.pop_latencies.length}
    <div class="stack">
      <span class="eyebrow">Valve POP latency from this connection</span>
      <PopLatencyTable rows={a.pop_latencies} showDistance={!!report.target_country} limit={10} />
    </div>
  {/if}

  <p class="disclaimer">{report.disclaimer}</p>
</div>

<style>
  .rep { display: flex; flex-direction: column; gap: var(--s6); }
  .verdict { display: flex; flex-direction: column; gap: 10px; padding: var(--s4) var(--s5); border-radius: 8px; background: var(--panel); border: 1px solid var(--line); border-left-width: 3px; }
  .verdict.good { border-left-color: var(--good); }
  .verdict.bad { border-left-color: var(--critical); }
  .verdict.warn { border-left-color: var(--warning); }
  .verdict.info { border-left-color: var(--ink-3); }
  .summary { font-size: 15px; line-height: 1.5; max-width: 860px; }
  ul { margin: 0; padding-left: 18px; color: var(--ink-2); font-size: 12.5px; display: flex; flex-direction: column; gap: 4px; }
  .cols { display: grid; grid-template-columns: 1.15fr 1fr; gap: var(--s6); }
  .qa { margin: 0; display: grid; grid-template-columns: 170px 1fr; }
  .qa dt, .qa dd { padding: 9px 0; border-top: 1px solid var(--line); font-size: 12.5px; }
  .qa dt { color: var(--ink-3); counter-increment: q; }
  .qa dt::before { content: counter(q) '. '; font-family: var(--font-mono); }
  .qa { counter-reset: q; }
  .qa dd { margin: 0; color: var(--ink-1); }
  .steps { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; }
  .steps li { display: flex; flex-direction: column; gap: 3px; padding: 8px 0; border-top: 1px solid var(--line); }
  .detail { color: var(--ink-2); font-size: 12px; padding-left: 22px; overflow-wrap: anywhere; }
  .disclaimer { font-size: 12px; color: var(--ink-3); max-width: 860px; }
  @media (max-width: 1150px) { .cols { grid-template-columns: 1fr; } }
</style>
