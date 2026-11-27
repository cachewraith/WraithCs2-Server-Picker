<script lang="ts">
  import type { VpnProfileView } from '$lib/types/api';
  import StatusBadge from './StatusBadge.svelte';
  import { dateTime } from '$lib/utils/format';
  import type { Snippet } from 'svelte';
  let { view, actions }: { view: VpnProfileView; actions?: Snippet } = $props();
  const p = $derived(view.profile);
  const s = $derived(view.summary);
</script>

<article class="card">
  <div class="spread">
    <div>
      <h2>{p.name}</h2>
      <div class="muted small">{p.provider ?? 'Provider not set'} · interface <span class="mono">{p.interface_name}</span></div>
    </div>
    <div class="row">
      {#if view.runtime.up && view.runtime.carries_internet}
        <StatusBadge level="good" label="Connected · full tunnel" />
      {:else if view.runtime.up}
        <StatusBadge level="warning" label="Up · not carrying internet traffic" />
      {:else if view.runtime.interface_exists}
        <StatusBadge level="warning" label="Interface down" />
      {:else}
        <StatusBadge level="unknown" label="Disconnected" />
      {/if}
    </div>
  </div>

  <dl>
    <dt>Endpoint</dt><dd class="mono">{p.endpoint ?? '—'}</dd>
    <dt>Expected exit</dt><dd>{p.expected_country ?? 'not set'}</dd>
    <dt>Last exit seen</dt><dd>{p.last_exit_ip ? `${p.last_exit_ip} (${p.last_exit_country ?? '?'} estimate) · ${dateTime(p.last_connected_at)}` : 'never connected'}</dd>
    {#if view.runtime.addresses.length}
      <dt>Assigned</dt><dd class="mono">{view.runtime.addresses.map((a) => `${a.address}/${a.prefix_len}`).join(', ')}</dd>
    {/if}
    {#if s}
      <dt>Tunnel</dt><dd>{s.full_tunnel_v4 ? 'Full tunnel (IPv4)' : 'Split tunnel'}{s.full_tunnel_v6 ? ' + IPv6' : ''}</dd>
      <dt>DNS</dt><dd class="mono">{s.dns_servers.length ? s.dns_servers.join(', ') : 'unchanged'}</dd>
      <dt>Keys</dt><dd>{s.private_key_well_formed ? 'private key present (never displayed)' : 'private key missing/invalid'}{s.peers.some((x) => x.has_preshared_key) ? ', preshared key present' : ''}</dd>
    {/if}
    <dt>Config file</dt><dd class="mono small">{p.config_path}</dd>
  </dl>
  {#if view.config_error}<div class="note">{view.config_error}</div>{/if}
  {#if s && s.errors.length}<div class="note">{s.errors.join('; ')}</div>{/if}
  {#if s && s.hooks.length}<div class="note">Contains {s.hooks.join(', ')} hooks; refused for connection (they would run commands as root).</div>{/if}
  {#if actions}<div class="row">{@render actions()}</div>{/if}
</article>

<style>
  .card { background: var(--surface-1); border: 1px solid var(--border); border-radius: 8px; padding: var(--space-4); display: flex; flex-direction: column; gap: var(--space-3); }
  dl { display: grid; grid-template-columns: 130px 1fr; gap: 4px 12px; margin: 0; }
  dt { color: var(--text-3); font-size: 12.5px; }
  dd { margin: 0; overflow-wrap: anywhere; }
</style>
