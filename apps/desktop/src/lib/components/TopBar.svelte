<script lang="ts">
  import { app } from '$lib/stores/app.svelte';
  import PathStrip from './PathStrip.svelte';
  import Icon from './Icon.svelte';
  const steam = $derived((app.status?.processes.steam_pids.length ?? 0) > 0);
  const cs2 = $derived((app.status?.processes.cs2_pids.length ?? 0) > 0);
</script>

<header class="topbar">
  <PathStrip />
  <div class="side">
    <div class="procs" aria-label="Game processes">
      <span class:on={steam} title={steam ? 'Steam is running' : 'Steam is not running'}><i></i>Steam</span>
      <span class:on={cs2} title={cs2 ? 'CS2 is running' : 'CS2 is not running'}><i></i>CS2</span>
    </div>
    <button class="ghost" onclick={() => app.refreshStatus()} disabled={app.statusLoading} aria-label="Refresh system status" title="Refresh">
      <Icon name="refresh" size={15} />
    </button>
  </div>
</header>

<style>
  .topbar { display: flex; align-items: center; gap: var(--s4); padding: 8px var(--s5) 8px var(--s4); border-bottom: 1px solid var(--line); background: var(--bg); position: sticky; top: 0; z-index: 10; min-height: 64px; }
  .side { display: flex; align-items: center; gap: var(--s2); flex-shrink: 0; }
  .procs { display: flex; gap: 12px; font: 500 11px/1 var(--font-mono); letter-spacing: 0.04em; color: var(--ink-3); padding-right: 6px; border-right: 1px solid var(--line); margin-right: 2px; height: 28px; align-items: center; }
  .procs span { display: inline-flex; align-items: center; gap: 6px; padding-right: 8px; }
  .procs i { width: 6px; height: 6px; border-radius: 50%; border: 1.5px solid var(--ink-3); }
  .procs .on { color: var(--ink-1); }
  .procs .on i { background: var(--good); border-color: var(--good); }
</style>
