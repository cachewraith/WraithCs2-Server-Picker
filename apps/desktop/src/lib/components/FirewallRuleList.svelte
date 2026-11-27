<script lang="ts">
  import type { FirewallInspectView } from '$lib/types/api';
  import { bytes, dateTime } from '$lib/utils/format';
  let { view }: { view: FirewallInspectView } = $props();
  const maxPk = $derived(Math.max(1, ...view.relays.map((r) => r.packets ?? 0)));
</script>

<div class="fw">
  <div class="grid g2">
    <div class="stack">
      <span class="eyebrow">Table inet wraithcs2</span>
      {#if !view.app_table.present}
        <p class="dim">Not present. No application rules are active.</p>
      {:else}
        <table>
          <thead><tr><th>Rule</th><th>Action</th><th class="r">Packets</th><th class="r">Bytes</th></tr></thead>
          <tbody>
            {#each view.app_table.rules as r}
              <tr><td>{r.comment ?? r.chain}</td><td>{r.verdict ?? 'count'}</td><td class="r">{r.packets ?? '—'}</td><td class="r">{bytes(r.bytes)}</td></tr>
            {/each}
          </tbody>
        </table>
        {#if view.app_table.unrecognized.length}<p class="callout warn">Unrecognised objects: {view.app_table.unrecognized.join(', ')}</p>{/if}
      {/if}
    </div>
    <div class="stack">
      <span class="eyebrow">All tables (read-only)</span>
      <table>
        <tbody>
          {#each view.tables as [family, name]}
            {@const ours = family === 'inet' && name === 'wraithcs2'}
            <tr><td class="mono">{family} {name}</td><td class="r dim" style="font-family:var(--font-sans)">{ours ? 'this app' : 'yours, never modified'}</td></tr>
          {/each}
        </tbody>
      </table>
    </div>
  </div>

  {#if view.relays.length}
    <div class="stack">
      <span class="eyebrow">Relay traffic counters</span>
      <table>
        <thead><tr><th>Relay</th><th>POP</th><th>Mode</th><th>Packets</th><th class="r">Bytes</th></tr></thead>
        <tbody>
          {#each view.relays as r}
            <tr class="hover">
              <td class="mono">{r.address}</td><td class="mono">{r.pop_code ?? '?'}</td><td>{r.blocked ? 'blocked (UDP)' : 'observed'}</td>
              <td class="pk"><span class="bar" style="width:{(((r.packets ?? 0) / maxPk) * 100).toFixed(1)}%"></span><span class="num small">{r.packets ?? '—'}</span></td>
              <td class="r">{bytes(r.bytes)}</td>
            </tr>
          {/each}
        </tbody>
      </table>
      <p class="muted small">A rising counter means this PC sent packets to that Valve POP. It shows relay traffic, not the game server's location. Read {dateTime(view.inspected_at)}.</p>
    </div>
  {/if}
</div>

<style>
  .fw { display: flex; flex-direction: column; gap: var(--s5); }
  .pk { display: flex; align-items: center; gap: 10px; min-width: 160px; }
  .bar { display: block; height: 6px; background: var(--accent); border-radius: 0 3px 3px 0; min-width: 2px; max-width: 70%; }
</style>
