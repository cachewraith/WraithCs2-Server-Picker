<script lang="ts">
  import type { MatchSession, VpnProfile } from '$lib/types/api';
  import { dateTime, ms, pct } from '$lib/utils/format';
  let { sessions, vpnProfiles, ondelete }: { sessions: MatchSession[]; vpnProfiles: VpnProfile[]; ondelete: (id: number) => void } = $props();
  const vpnName = (id: number | null) => (id === null ? 'Direct' : vpnProfiles.find((p) => p.id === id)?.name ?? `#${id}`);
  const resultLabel: Record<string, string> = {
    russian_server: 'Russian server (confirmed)',
    other_server: 'Other server',
    unknown: 'Unknown',
    failed_to_queue: 'Could not queue'
  };
</script>

<div class="scroll-x">
  <table>
    <thead>
      <tr><th>Played</th><th>Mode</th><th>VPN</th><th>Exit country</th><th>Relay POP</th><th>Server</th><th class="num">Ping</th><th class="num">Loss</th><th>Result</th><th></th></tr>
    </thead>
    <tbody>
      {#each sessions as s (s.id)}
        <tr>
          <td>{dateTime(s.played_at)}</td>
          <td>{s.mode}</td>
          <td>{vpnName(s.vpn_profile_id)}</td>
          <td>{s.public_ip_country ?? 'Unknown'}</td>
          <td class="mono">{s.relay_pop ?? '—'}</td>
          <td>{[s.server_location, s.server_country].filter(Boolean).join(', ') || 'Unknown'}{#if s.server_ip}<div class="mono small muted">{s.server_ip}</div>{/if}</td>
          <td class="num">{ms(s.ping_ms)}</td>
          <td class="num">{pct(s.packet_loss)}</td>
          <td>{resultLabel[s.result] ?? s.result}{#if s.notes}<div class="small muted">{s.notes}</div>{/if}</td>
          <td><button class="ghost small" onclick={() => ondelete(s.id)} aria-label="Delete record from {dateTime(s.played_at)}">Delete</button></td>
        </tr>
      {/each}
    </tbody>
  </table>
</div>
