<script lang="ts">
  import { toasts } from '$lib/stores/toasts.svelte';
  import StatusBadge from './StatusBadge.svelte';
  import Icon from './Icon.svelte';
  const level = { info: 'info', success: 'good', error: 'critical', warning: 'warning' } as const;
  const label = { info: 'Note', success: 'Done', error: 'Error', warning: 'Check' } as const;
</script>

<div class="toasts" aria-live="polite">
  {#each toasts.items as t (t.id)}
    <div class="toast" role={t.kind === 'error' ? 'alert' : 'status'}>
      <StatusBadge level={level[t.kind]} label={label[t.kind]} />
      <span class="msg">{t.message}</span>
      <button class="ghost sm" aria-label="Dismiss" onclick={() => toasts.dismiss(t.id)}><Icon name="close" size={13} /></button>
    </div>
  {/each}
</div>

<style>
  .toasts { position: fixed; right: 24px; bottom: 24px; display: flex; flex-direction: column; gap: 8px; z-index: 60; width: min(440px, 90vw); }
  .toast { display: flex; align-items: flex-start; gap: 12px; background: var(--raise); border: 1px solid var(--line-strong); border-radius: 8px; padding: 10px 6px 10px 12px; box-shadow: 0 12px 40px rgba(0, 0, 0, 0.45); font-size: 12.5px; }
  .msg { flex: 1; overflow-wrap: anywhere; padding-top: 1px; color: var(--ink-1); }
</style>
