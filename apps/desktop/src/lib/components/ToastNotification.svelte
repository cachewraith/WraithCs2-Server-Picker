<script lang="ts">
  import { toasts } from '$lib/stores/toasts.svelte';
  import StatusBadge from './StatusBadge.svelte';
  import Icon from './Icon.svelte';
  const level = { info: 'info', success: 'good', error: 'critical', warning: 'warning' } as const;
</script>

<div class="toasts" aria-live="polite">
  {#each toasts.items as t (t.id)}
    <div class="toast" role={t.kind === 'error' ? 'alert' : 'status'}>
      <StatusBadge level={level[t.kind]} label={t.kind === 'success' ? 'Done' : undefined} />
      <span class="msg">{t.message}</span>
      <button class="ghost" aria-label="Dismiss" onclick={() => toasts.dismiss(t.id)}><Icon name="close" size={14} /></button>
    </div>
  {/each}
</div>

<style>
  .toasts { position: fixed; right: 20px; bottom: 20px; display: flex; flex-direction: column; gap: 8px; z-index: 50; max-width: 480px; }
  .toast {
    display: flex; align-items: flex-start; gap: 10px;
    background: var(--surface-2); border: 1px solid var(--border-strong);
    border-radius: 8px; padding: 10px 8px 10px 12px; box-shadow: 0 6px 24px rgba(0,0,0,0.4);
  }
  .msg { flex: 1; overflow-wrap: anywhere; padding-top: 2px; }
  button { min-height: 24px; padding: 2px 6px; }
</style>
