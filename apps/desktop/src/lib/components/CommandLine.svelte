<script lang="ts">
  // A shell command the user may need to run themselves, with copy.
  import CopyButton from './CopyButton.svelte';
  let { cmd }: { cmd: string } = $props();
</script>

<div class="cl"><code>{cmd}</code><CopyButton text={cmd} /></div>

<style>
  .cl { display: flex; align-items: center; justify-content: space-between; gap: 8px; background: var(--bg); border: 1px solid var(--line); border-radius: var(--r); padding: 4px 4px 4px 12px; }
  code { color: var(--ink-1); overflow-x: auto; white-space: nowrap; padding: 4px 0; }
</style>
