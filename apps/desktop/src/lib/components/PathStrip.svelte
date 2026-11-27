<script lang="ts">
  // The network path as the app currently knows it. Unknown hops stay
  // unknown; the Valve node shows the lowest *measured* POP, never "in use".
  import { goto } from '$app/navigation';
  import { app } from '$lib/stores/app.svelte';

  type State = 'ok' | 'neutral' | 'unknown';
  interface Hop { key: string; label: string; value: string; sub: string; state: State; action: () => void; hint: string }

  const st = $derived(app.status);
  const iface = $derived(st?.interfaces.find((i) => i.name === st?.internet_interface));
  const v4 = $derived(iface?.addresses.find((a) => a.scope === 'global' && a.address.includes('.')));
  const tunnelProfile = $derived(app.vpnProfiles.find((v) => v.profile.interface_name === st?.vpn_full_tunnel));
  const best = $derived(app.sweep?.rows.find((r) => r.stats.avg_ms !== null && r.stats.packet_loss_pct < 50));
  const ip = $derived(app.publicIp?.info);

  const hops = $derived<Hop[]>([
    {
      key: 'pc', label: 'This PC', value: st?.internet_interface ?? '—', sub: v4 ? v4.address : 'no IPv4 address',
      state: st ? 'ok' : 'unknown', action: () => goto('/diagnostics'), hint: 'Interfaces and routes'
    },
    {
      key: 'gw', label: 'Router', value: st?.internet_gateway ?? (st ? 'none' : '—'), sub: 'default gateway',
      state: st?.internet_gateway ? 'ok' : 'unknown', action: () => goto('/diagnostics'), hint: 'Routing table'
    },
    {
      key: 'vpn', label: 'Tunnel', value: st?.vpn_full_tunnel ?? 'Direct', sub: st?.vpn_full_tunnel ? (tunnelProfile?.profile.name ?? 'WireGuard full tunnel') : 'no VPN in path',
      state: st?.vpn_full_tunnel ? 'ok' : 'neutral', action: () => goto('/vpn'), hint: 'VPN profiles'
    },
    {
      key: 'exit', label: 'Internet exit', value: ip ? `${ip.country_code ?? '??'} · ${ip.ip}` : app.publicIpLoading ? 'checking…' : 'Not checked',
      sub: ip ? `${ip.isp ?? 'ISP not reported'} · estimate` : 'click to check public IP',
      state: ip ? 'ok' : 'unknown', action: () => app.refreshPublicIp(true), hint: 'Check public IP (contacts your geolocation provider)'
    },
    {
      key: 'valve', label: 'Valve relay', value: best ? `${best.code} · ${best.stats.avg_ms?.toFixed(0)} ms` : 'Not measured',
      sub: best ? 'lowest measured POP' : 'measure on Server regions',
      state: best ? 'ok' : 'unknown', action: () => goto('/regions'), hint: 'Server regions'
    }
  ]);
</script>

<ol class="path" aria-label="Network path">
  {#each hops as h, i (h.key)}
    <li>
      <button class="hop {h.state}" onclick={h.action} title={h.hint}>
        <span class="lbl"><span class="dot" aria-hidden="true"></span>{h.label}</span>
        <span class="val mono">{h.value}</span>
        <span class="sub">{h.sub}</span>
      </button>
      {#if i < hops.length - 1}<span class="link" aria-hidden="true"></span>{/if}
    </li>
  {/each}
</ol>

<style>
  .path { list-style: none; margin: 0; padding: 0; display: flex; align-items: stretch; min-width: 0; flex: 1; }
  li { display: flex; align-items: center; flex: 1; min-width: 0; }
  .hop { all: unset; box-sizing: border-box; cursor: pointer; display: flex; flex-direction: column; gap: 2px; padding: 6px 10px; border-radius: var(--r); min-width: 0; flex: 1; }
  .hop:hover { background: var(--panel); }
  .hop:focus-visible { outline: 2px solid var(--accent); }
  .lbl { display: flex; align-items: center; gap: 6px; font: 500 10px/1 var(--font-mono); letter-spacing: 0.08em; text-transform: uppercase; color: var(--ink-3); }
  .dot { width: 6px; height: 6px; border-radius: 50%; border: 1.5px solid var(--ink-3); }
  .ok .dot { background: var(--ink-1); border-color: var(--ink-1); }
  .neutral .dot { border-color: var(--ink-2); }
  .val { font-size: 12.5px; color: var(--ink-1); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .unknown .val { color: var(--ink-3); }
  .sub { font-size: 11px; color: var(--ink-3); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .link { width: 18px; flex-shrink: 0; height: 1px; background: var(--line-strong); position: relative; }
  .link::after { content: ''; position: absolute; right: 0; top: -2.5px; width: 5px; height: 5px; border-top: 1px solid var(--line-strong); border-right: 1px solid var(--line-strong); transform: rotate(45deg); }
</style>
