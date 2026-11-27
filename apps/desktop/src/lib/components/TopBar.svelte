<script lang="ts">
  import { app } from '$lib/stores/app.svelte';
  import ConnectionStatus from './ConnectionStatus.svelte';
  import StatusBadge from './StatusBadge.svelte';
  import Icon from './Icon.svelte';
  const cs2 = $derived((app.status?.processes.cs2_pids.length ?? 0) > 0);
  const steam = $derived((app.status?.processes.steam_pids.length ?? 0) > 0);
</script>

<header class="topbar">
  <ConnectionStatus status={app.status} />
  <div class="row">
    <StatusBadge level={steam ? 'good' : 'unknown'} label={steam ? 'Steam running' : 'Steam not running'} />
    <StatusBadge level={cs2 ? 'good' : 'unknown'} label={cs2 ? 'CS2 running' : 'CS2 not running'} />
    {#if app.info && !app.info.helper.path}
      <StatusBadge level="warning" label="Privileged helper unavailable" />
    {:else if app.info?.helper.development}
      <StatusBadge level="warning" label="Development helper" />
    {/if}
    <button class="ghost" onclick={() => app.refreshStatus()} disabled={app.statusLoading} aria-label="Refresh system status">
      <Icon name="refresh" size={15} />
    </button>
  </div>
</header>

<style>
  .topbar {
    display: flex; justify-content: space-between; align-items: center; gap: var(--space-3);
    padding: 10px var(--space-6); border-bottom: 1px solid var(--border); background: var(--bg);
    position: sticky; top: 0; z-index: 5;
  }
</style>
