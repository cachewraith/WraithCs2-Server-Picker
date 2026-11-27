<script lang="ts">
  // Uniform loading / error / empty presentation.
  import type { Snippet } from 'svelte';
  import StatusBadge from './StatusBadge.svelte';
  let { loading = false, error = null, empty = false, emptyText = 'Nothing here yet.', emptyAction, children }: {
    loading?: boolean; error?: string | null; empty?: boolean; emptyText?: string; emptyAction?: Snippet; children?: Snippet;
  } = $props();
</script>

{#if error}
  <div class="err" role="alert"><StatusBadge level="critical" label="Error" /><span>{error}</span></div>
{/if}
{#if loading}
  <div class="loading" aria-live="polite"><span class="bar"></span><span>Working…</span></div>
{:else if empty && !error}
  <div class="empty"><p>{emptyText}</p>{#if emptyAction}<div>{@render emptyAction()}</div>{/if}</div>
{:else if children}
  {@render children()}
{/if}

<style>
  .err { display: flex; gap: 10px; align-items: flex-start; padding: 10px 12px; border: 1px solid rgba(208, 59, 59, 0.4); border-radius: var(--r); background: rgba(208, 59, 59, 0.06); margin-bottom: 12px; overflow-wrap: anywhere; font-size: 12.5px; }
  .loading { display: flex; align-items: center; gap: 12px; color: var(--ink-3); font-size: 12.5px; padding: 6px 0; }
  .bar { width: 64px; height: 2px; background: var(--line); position: relative; overflow: hidden; border-radius: 2px; }
  .bar::after { content: ''; position: absolute; inset: 0; width: 40%; background: var(--ink-2); animation: slide 1.1s var(--ease) infinite; }
  @keyframes slide { from { transform: translateX(-100%); } to { transform: translateX(260%); } }
  .empty { display: flex; flex-direction: column; align-items: flex-start; gap: 12px; padding: var(--s5); border: 1px dashed var(--line-strong); border-radius: 8px; color: var(--ink-2); }
</style>
