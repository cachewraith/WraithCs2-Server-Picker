<script lang="ts">
  import type { Snippet } from 'svelte';
  let { title, subtitle, actions, children, padded = true }: {
    title?: string; subtitle?: string; actions?: Snippet; children: Snippet; padded?: boolean;
  } = $props();
</script>

<section class="panel">
  {#if title || actions}
    <header>
      <div>
        {#if title}<h2>{title}</h2>{/if}
        {#if subtitle}<p class="muted small">{subtitle}</p>{/if}
      </div>
      {#if actions}<div class="row">{@render actions()}</div>{/if}
    </header>
  {/if}
  <div class:padded>{@render children()}</div>
</section>

<style>
  .panel {
    background: var(--surface-1);
    border: 1px solid var(--border);
    border-radius: 8px;
    min-width: 0;
  }
  header {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    gap: var(--space-3);
    padding: var(--space-3) var(--space-4);
    border-bottom: 1px solid var(--border);
  }
  .padded { padding: var(--space-4); }
</style>
