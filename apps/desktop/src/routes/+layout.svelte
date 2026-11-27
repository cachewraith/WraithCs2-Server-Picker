<script lang="ts">
  import '../app.css';
  import { onMount } from 'svelte';
  import type { Snippet } from 'svelte';
  import AppShell from '$lib/layouts/AppShell.svelte';
  import { app } from '$lib/stores/app.svelte';
  let { children }: { children: Snippet } = $props();
  onMount(() => {
    void app.start();
    return () => app.stop();
  });
</script>

<AppShell>{@render children()}</AppShell>
