<script lang="ts">
  import type { Snippet } from 'svelte';
  let { title, description, actions, meta }: { title: string; description?: string; actions?: Snippet; meta?: Snippet } = $props();
</script>

<header class="ph">
  <div class="t">
    <h1>{title}</h1>
    {#if description}<p>{description}</p>{/if}
    {#if meta}<div class="meta">{@render meta()}</div>{/if}
  </div>
  {#if actions}<div class="row a">{@render actions()}</div>{/if}
</header>

<style>
  .ph { display: flex; align-items: flex-end; justify-content: space-between; gap: var(--s5); }
  .t { display: flex; flex-direction: column; gap: 6px; min-width: 0; }
  p { color: var(--ink-2); max-width: 680px; }
  .meta { margin-top: 2px; }
  .a { flex-shrink: 0; }
</style>
