<script lang="ts">
  // Compact connection state: which interface carries internet traffic and
  // whether that is a WireGuard tunnel.
  import type { SystemStatus } from '$lib/types/api';
  import StatusBadge from './StatusBadge.svelte';
  let { status }: { status: SystemStatus | null } = $props();
  const vpn = $derived(status?.vpn_full_tunnel ?? null);
</script>

{#if status}
  <div class="row">
    {#if vpn}
      <StatusBadge level="good" label="VPN: {vpn}" />
    {:else}
      <StatusBadge level="unknown" label="No VPN tunnel" />
    {/if}
    <span class="muted small">via {status.internet_interface ?? 'unknown'}</span>
  </div>
{:else}
  <span class="muted small">Status unavailable</span>
{/if}
