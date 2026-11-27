<script lang="ts">
  import type { Confidence } from '$lib/types/api';
  import { confidenceLabel } from '$lib/utils/format';
  let { value, title }: { value: Confidence; title?: string } = $props();
</script>

<span class="conf {value}" title={title ?? confidenceLabel[value]}>{confidenceLabel[value]}</span>

<style>
  .conf {
    font-size: 11px;
    padding: 1px 6px;
    border-radius: 4px;
    border: 1px dashed var(--border-strong);
    color: var(--text-2);
    white-space: nowrap;
  }
  .verified { border-style: solid; color: var(--text-1); }
  .sourced { border-style: solid; }
  .estimated, .unknown { color: var(--text-3); }
</style>
