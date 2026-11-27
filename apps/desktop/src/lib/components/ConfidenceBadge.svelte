<script lang="ts">
  import type { Confidence } from '$lib/types/api';
  import { confidenceLabel } from '$lib/utils/format';
  let { value, title }: { value: Confidence; title?: string } = $props();
</script>

<span class="conf {value}" title={title ?? confidenceLabel[value]}>{confidenceLabel[value]}</span>

<style>
  .conf { font: 500 10.5px/1 var(--font-mono); letter-spacing: 0.04em; text-transform: uppercase; padding: 3px 6px; border-radius: 3px; color: var(--ink-3); border: 1px dashed var(--line-strong); white-space: nowrap; }
  .verified, .sourced { border-style: solid; color: var(--ink-2); }
</style>
