<script lang="ts">
  // Instrument readout: small label, large mono value, optional unit and sub.
  import type { Snippet } from 'svelte';
  let { label, value, unit, sub, size = 'md', extra }: {
    label: string; value: string; unit?: string; sub?: string | null; size?: 'sm' | 'md' | 'lg'; extra?: Snippet;
  } = $props();
</script>

<div class="ro {size}">
  <div class="label">{label}</div>
  <div class="value num">{value}{#if unit && value !== '—'}<span class="unit">{unit}</span>{/if}</div>
  {#if sub}<div class="sub">{sub}</div>{/if}
  {#if extra}<div class="extra">{@render extra()}</div>{/if}
</div>

<style>
  .ro { display: flex; flex-direction: column; gap: 4px; min-width: 0; }
  .label { font-size: 12px; color: var(--ink-3); }
  .value { color: var(--ink-1); letter-spacing: -0.02em; overflow-wrap: anywhere; line-height: 1.1; }
  .sm .value { font-size: 15px; letter-spacing: -0.01em; }
  .md .value { font-size: 22px; }
  .lg .value { font-size: 38px; font-weight: 500; }
  .unit { font-size: 0.5em; color: var(--ink-3); margin-left: 4px; letter-spacing: 0; }
  .sub { font-size: 12px; color: var(--ink-2); overflow-wrap: anywhere; }
  .extra { margin-top: 2px; }
</style>
