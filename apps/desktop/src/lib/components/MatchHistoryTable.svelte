<script lang="ts">
  import type { MatchSession, VpnProfile } from '$lib/types/api';
  import { dateTime, ms, pct } from '$lib/utils/format';
  import StatusBadge from './StatusBadge.svelte';
  let { sessions, vpnProfiles, ondelete }: { sessions: MatchSession[]; vpnProfiles: VpnProfile[]; ondelete: (id: number) => void } = $props();
  const vpnName = (id: number | null) => (id === null ? 'Direct' : (vpnProfiles.find((p) => p.id === id)?.name ?? `#${id}`));
  const result = {
    russian_server: { level: 'good', label: 'Russian server' },
    other_server: { level: 'info', label: 'Other server' },
    unknown: { level: 'unknown', label: 'Unknown' },
    failed_to_queue: { level: 'warning', label: "Couldn't queue" }
  } as const;
</script>

<div class="scroll-x">
  <table>
    <thead>
      <tr><th>Played</th><th>Mode</th><th>Route</th><th>Relay</th><th>Server</th><th class="r">Ping</th><th class="r">Loss</th><th>Result</th><th></th></tr>
    </thead>
    <tbody>
      {#each sessions as s (s.id)}
        <tr class="hover">
          <td class="dim nowrap">{dateTime(s.played_at)}</td>
          <td style="text-transform:capitalize">{s.mode}</td>
          <td>{vpnName(s.vpn_profile_id)}<span class="muted small"> · exit {s.public_ip_country ?? '?'}</span></td>
          <td class="mono">{s.relay_pop ?? '—'}</td>
          <td>{[s.server_location, s.server_country].filter(Boolean).join(', ') || 'Unknown'}{#if s.server_ip}<div class="mono small muted">{s.server_ip}</div>{/if}{#if s.notes}<div class="small muted">{s.notes}</div>{/if}</td>
          <td class="r">{ms(s.ping_ms)}</td>
          <td class="r">{pct(s.packet_loss)}</td>
          <td><StatusBadge level={result[s.result].level} label={result[s.result].label} quiet={s.result !== 'russian_server'} /></td>
          <td class="r"><button class="ghost sm" onclick={() => ondelete(s.id)} aria-label="Delete record from {dateTime(s.played_at)}">Delete</button></td>
        </tr>
      {/each}
    </tbody>
  </table>
</div>
