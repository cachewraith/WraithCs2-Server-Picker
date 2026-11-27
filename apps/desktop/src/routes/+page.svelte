<script lang="ts">
  import { onMount } from 'svelte';
  import { app } from '$lib/stores/app.svelte';
  import { api } from '$lib/services/api';
  import type { DiagnosticReportRow, RegionProfile } from '$lib/types/api';
  import PageHeader from '$lib/components/PageHeader.svelte';
  import Section from '$lib/components/Section.svelte';
  import Readiness from '$lib/components/Readiness.svelte';
  import PingMonitor from '$lib/components/PingMonitor.svelte';
  import ConfidenceBadge from '$lib/components/ConfidenceBadge.svelte';
  import AsyncState from '$lib/components/AsyncState.svelte';
  import { relative } from '$lib/utils/format';

  let lastReport = $state<DiagnosticReportRow | null>(null);
  let profiles = $state<RegionProfile[]>([]);

  onMount(async () => {
    [lastReport, profiles] = await Promise.all([api.latestReport().catch(() => null), api.regionProfiles().catch(() => [])]);
  });

  const st = $derived(app.status);
  const ip = $derived(app.publicIp?.info ?? null);
  const active = $derived(profiles.find((p) => p.id === app.settings?.active_profile_id) ?? null);
  const best = $derived(app.sweep?.rows.find((r) => r.stats.avg_ms !== null));
  const dns = $derived(st?.dns.servers.map((s) => s.address).join(', ') || '—');
</script>

<div class="page">
  <PageHeader title="Overview" description="What this machine's connection looks like right now. Every value is measured here or comes from a named source.">
    {#snippet actions()}
      <button onclick={() => app.refreshPublicIp(true)} disabled={app.publicIpLoading}>{app.publicIpLoading ? 'Checking…' : 'Check public IP'}</button>
      <a class="btn primary" href="/matchmaking">Run diagnostics</a>
    {/snippet}
  </PageHeader>

  <AsyncState error={app.statusError} />
  <Readiness />

  <Section label="Live link">
    <PingMonitor />
  </Section>

  <Section label="Where you play" description="Four different things. Only the first can be determined from outside the game.">
    <div class="ledger">
      <div class="cell">
        <div class="k">Public IP country</div>
        <div class="v">{ip ? (ip.country_name ?? ip.country_code ?? 'Unknown') : 'Not checked'}</div>
        <div class="s">{#if ip}<span>{ip.isp ?? 'ISP not reported'}</span> <ConfidenceBadge value="estimated" title="IP geolocation from {ip.provider}" />{:else}Press "Check public IP"{/if}</div>
      </div>
      <div class="cell">
        <div class="k">Steam relay</div>
        <div class="v">{best ? best.code : 'Not observed'}</div>
        <div class="s">{best ? `lowest measured POP · ${best.stats.avg_ms?.toFixed(0)} ms · ${relative(app.sweep?.at)}` : 'Measure POPs, or count relay traffic on the Firewall page'}</div>
      </div>
      <div class="cell">
        <div class="k">Game server</div>
        <div class="v">Unknown</div>
        <div class="s">Steam Datagram Relay hides the server address. Record what you see in game under Match history.</div>
      </div>
      <div class="cell">
        <div class="k">Region preference</div>
        <div class="v">{active?.country_code ?? app.settings?.target_country ?? '—'}</div>
        <div class="s">{active ? `profile "${active.name}"` : 'no profile selected'}. CS2 has no region selector; Valve's matchmaker decides.</div>
      </div>
    </div>
  </Section>

  <Section label="System">
    <div class="sys">
      <div><span class="k">Interface</span><span class="mono">{st?.internet_interface ?? '—'}</span></div>
      <div><span class="k">Gateway</span><span class="mono">{st?.internet_gateway ?? '—'}</span></div>
      <div><span class="k">WireGuard</span><span class="mono">{st?.wireguard.length ? st.wireguard.map((w) => w.name + (w.profile_id === null ? '' : '*')).join(', ') : 'none'}</span></div>
      <div><span class="k">DNS</span><span class="mono">{dns}</span></div>
      <div><span class="k">Profile</span><span>{active?.name ?? 'none'}</span></div>
      <div><span class="k">Last diagnostics</span><span>{lastReport ? relative(lastReport.created_at) : 'never'}</span></div>
    </div>
  </Section>
</div>

<style>
  .ledger { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); border-top: 1px solid var(--line); border-bottom: 1px solid var(--line); }
  .cell { padding: var(--s4) var(--s4) var(--s4) 0; display: flex; flex-direction: column; gap: 6px; }
  .cell + .cell { border-left: 1px solid var(--line); padding-left: var(--s4); }
  .k { font-size: 12px; color: var(--ink-3); }
  .v { font-size: 18px; font-weight: 500; letter-spacing: -0.01em; }
  .s { font-size: 12px; color: var(--ink-2); line-height: 1.45; }
  .sys { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 0 var(--s5); }
  .sys > div { display: flex; justify-content: space-between; gap: 12px; padding: 9px 0; border-top: 1px solid var(--line); font-size: 12.5px; min-width: 0; }
  .sys > div > :last-child { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  @media (max-width: 1180px) { .ledger { grid-template-columns: repeat(2, 1fr); } .sys { grid-template-columns: repeat(2, 1fr); } }
</style>
