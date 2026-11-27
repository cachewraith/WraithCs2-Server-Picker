<script lang="ts">
  // Uniform loading / error / empty presentation.
  import type { Snippet } from 'svelte';
  let { loading = false, error = null, empty = false, emptyText = 'Nothing to show yet.', children }: {
    loading?: boolean; error?: string | null; empty?: boolean; emptyText?: string; children?: Snippet;
  } = $props();
</script>

{#if error}
  <div class="error" role="alert"><strong>Error.</strong> {error}</div>
{/if}
{#if loading}
  <div class="loading" aria-live="polite"><span class="spinner" aria-hidden="true"></span> Working…</div>
{:else if empty && !error}
  <div class="empty">{emptyText}</div>
{:else if children}
  {@render children()}
{/if}

<style>
  .error {
    border: 1px solid rgba(208, 59, 59, 0.6);
    background: rgba(208, 59, 59, 0.08);
    padding: 8px 12px;
    border-radius: var(--radius);
    margin-bottom: 8px;
    overflow-wrap: anywhere;
  }
  .loading, .empty { color: var(--text-3); padding: 8px 0; display: flex; align-items: center; gap: 8px; }
  .spinner {
    width: 14px; height: 14px; border-radius: 50%;
    border: 2px solid var(--border-strong); border-top-color: var(--accent);
    animation: spin 0.9s linear infinite;
  }
  @keyframes spin { to { transform: rotate(360deg); } }
  @media (prefers-reduced-motion: reduce) { .spinner { animation: none; } }
</style>
