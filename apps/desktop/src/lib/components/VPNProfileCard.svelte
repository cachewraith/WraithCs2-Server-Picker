<script lang="ts">
  import type { VpnProfileView } from '$lib/types/api';
  import StatusBadge from './StatusBadge.svelte';
  import { relative } from '$lib/utils/format';
  import type { Snippet } from 'svelte';
  let { view, actions, children }: { view: VpnProfileView; actions?: Snippet; children?: Snippet } = $props();
  const p = $derived(view.profile);
  const s = $derived(view.summary);
  const state = $derived(
    view.runtime.up && view.runtime.carries_internet
      ? { level: 'good', label: 'Connected' }
      : view.runtime.up
        ? { level: 'warning', label: 'Up, not routing traffic' }
        : view.runtime.interface_exists
          ? { level: 'warning', label: 'Interface down' }
          : { level: 'unknown', label: 'Disconnected' }
  ) as { level: 'good' | 'warning' | 'unknown'; label: string };
</script>

<article class="vpn" class:live={view.runtime.up}>
  <div class="top spread">
    <div class="id">
      <h2>{p.name}</h2>
      <span class="muted small mono">{p.interface_name}{p.provider ? ` · ${p.provider}` : ''}</span>
    </div>
    <StatusBadge level={state.level} label={state.label} />
  </div>

  <dl>
    <div><dt>Endpoint</dt><dd class="mono">{p.endpoint ?? '—'}</dd></div>
    <div><dt>Expected exit</dt><dd>{p.expected_country ?? '—'}</dd></div>
    <div><dt>Tunnel</dt><dd>{s ? (s.full_tunnel_v4 ? 'Full' : 'Split') + (s.full_tunnel_v6 ? ' · IPv4+6' : '') : '—'}</dd></div>
    <div><dt>DNS</dt><dd class="mono">{s?.dns_servers.length ? s.dns_servers.join(', ') : 'unchanged'}</dd></div>
    <div><dt>Last exit</dt><dd>{p.last_exit_ip ? `${p.last_exit_country ?? '?'} · ${relative(p.last_connected_at)}` : 'never connected'}</dd></div>
    {#if view.runtime.addresses.length}<div><dt>Assigned</dt><dd class="mono">{view.runtime.addresses.map((a) => `${a.address}/${a.prefix_len}`).join(', ')}</dd></div>{/if}
  </dl>

  {#if view.config_error}<p class="callout bad">{view.config_error}</p>{/if}
  {#if s && s.errors.length}<p class="callout bad">{s.errors.join('; ')}</p>{/if}
  {#if s && s.hooks.length}<p class="callout warn">Contains {s.hooks.join(', ')}; connecting is refused because these run commands as root.</p>{/if}
  {#if children}{@render children()}{/if}
  {#if actions}<div class="row act">{@render actions()}</div>{/if}
</article>

<style>
  .vpn { border: 1px solid var(--line); border-radius: 8px; padding: var(--s4) var(--s5); display: flex; flex-direction: column; gap: var(--s4); background: var(--bg); }
  .vpn.live { border-color: var(--line-strong); background: var(--panel); }
  .id { display: flex; flex-direction: column; gap: 2px; }
  dl { margin: 0; display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 12px 20px; }
  dt { font-size: 11.5px; color: var(--ink-3); margin-bottom: 2px; }
  dd { margin: 0; font-size: 12.5px; overflow-wrap: anywhere; }
  .act { padding-top: var(--s3); border-top: 1px solid var(--line); }
</style>
