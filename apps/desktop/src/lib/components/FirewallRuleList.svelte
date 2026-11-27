<script lang="ts">
  import type { FirewallInspectView } from '$lib/types/api';
  import { bytes } from '$lib/utils/format';
  let { view }: { view: FirewallInspectView } = $props();
</script>

<div class="grid cols-2">
  <div>
    <h3>Rules in table inet wraithcs2</h3>
    {#if !view.app_table.present}
      <p class="muted">The application table does not exist. No application rules are active.</p>
    {:else}
      <table>
        <thead><tr><th>Chain</th><th>Rule</th><th>Verdict</th><th class="num">Packets</th><th class="num">Bytes</th></tr></thead>
        <tbody>
          {#each view.app_table.rules as r}
            <tr><td class="mono">{r.chain}</td><td>{r.comment ?? '—'}</td><td>{r.verdict ?? 'count only'}</td><td class="num">{r.packets ?? '—'}</td><td class="num">{bytes(r.bytes)}</td></tr>
          {/each}
        </tbody>
      </table>
      {#if view.app_table.unrecognized.length}
        <p class="note">Unrecognised objects in the table: {view.app_table.unrecognized.join(', ')}</p>
      {/if}
    {/if}
  </div>
  <div>
    <h3>All tables in the ruleset (read-only)</h3>
    <table>
      <thead><tr><th>Family</th><th>Table</th><th>Owner</th></tr></thead>
      <tbody>
        {#each view.tables as [family, name]}
          <tr><td class="mono">{family}</td><td class="mono">{name}</td><td>{family === 'inet' && name === 'wraithcs2' ? 'this application' : 'not managed — never modified'}</td></tr>
        {/each}
      </tbody>
    </table>
  </div>
</div>

{#if view.relays.length}
  <h3 style="margin-top:16px">Relay counters</h3>
  <table>
    <thead><tr><th>Relay</th><th>POP</th><th>Mode</th><th class="num">Packets</th><th class="num">Bytes</th></tr></thead>
    <tbody>
      {#each view.relays as r}
        <tr><td class="mono">{r.address}</td><td class="mono">{r.pop_code ?? '?'}</td><td>{r.blocked ? 'blocked (UDP)' : 'observed'}</td><td class="num">{r.packets ?? '—'}</td><td class="num">{bytes(r.bytes)}</td></tr>
      {/each}
    </tbody>
  </table>
  <p class="muted small">Observed counters increase when this machine sends packets to a relay, which shows which Valve POPs CS2 actually talks to. Counters show relay traffic, not the game server location.</p>
{/if}
