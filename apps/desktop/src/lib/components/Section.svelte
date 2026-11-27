<script lang="ts">
  // Page section: mono eyebrow label with a hairline, optional title/actions.
  // `boxed` draws a panel; by default sections sit directly on the canvas.
  import type { Snippet } from 'svelte';
  let { label, title, description, actions, children, boxed = false, id }: {
    label?: string; title?: string; description?: string; actions?: Snippet; children: Snippet; boxed?: boolean; id?: string;
  } = $props();
</script>

<section class:boxed {id}>
  {#if label || title || actions}
    <header>
      <div class="titles">
        {#if label}<div class="eyebrow-row"><span class="eyebrow">{label}</span><span class="rule"></span></div>{/if}
        {#if title}<h2>{title}</h2>{/if}
        {#if description}<p class="desc">{description}</p>{/if}
      </div>
      {#if actions}<div class="row actions">{@render actions()}</div>{/if}
    </header>
  {/if}
  <div class="body">{@render children()}</div>
</section>

<style>
  section { display: flex; flex-direction: column; gap: var(--s4); min-width: 0; }
  section.boxed { background: var(--panel); border: 1px solid var(--line); border-radius: 8px; padding: var(--s4) var(--s5) var(--s5); }
  header { display: flex; justify-content: space-between; align-items: flex-end; gap: var(--s4); }
  .titles { display: flex; flex-direction: column; gap: 6px; flex: 1; min-width: 0; }
  .eyebrow-row { display: flex; align-items: center; gap: 10px; }
  .rule { flex: 1; height: 1px; background: var(--line); }
  .desc { color: var(--ink-2); font-size: 12.5px; max-width: 720px; }
  .actions { flex-shrink: 0; }
  .body { min-width: 0; }
</style>
