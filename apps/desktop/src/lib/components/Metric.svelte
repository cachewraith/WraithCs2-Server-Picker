<script lang="ts">
  import type { Snippet } from 'svelte';
  let { label, value, sub, extra }: { label: string; value: string; sub?: string | null; extra?: Snippet } = $props();
</script>

<div class="metric">
  <div class="label">{label}</div>
  <div class="value">{value}</div>
  {#if sub}<div class="sub">{sub}</div>{/if}
  {#if extra}<div class="extra">{@render extra()}</div>{/if}
</div>

<style>
  .metric { display: flex; flex-direction: column; gap: 2px; min-width: 0; }
  .label { font-size: 12px; color: var(--text-3); }
  .value { font-size: 18px; font-weight: 600; font-variant-numeric: tabular-nums; overflow-wrap: anywhere; }
  .sub { font-size: 12px; color: var(--text-2); overflow-wrap: anywhere; }
  .extra { margin-top: 4px; }
</style>
