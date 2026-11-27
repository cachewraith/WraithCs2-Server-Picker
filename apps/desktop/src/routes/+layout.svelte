<script lang="ts">
  import '@fontsource/ibm-plex-sans/400.css';
  import '@fontsource/ibm-plex-sans/500.css';
  import '@fontsource/ibm-plex-sans/600.css';
  import '@fontsource/ibm-plex-mono/400.css';
  import '@fontsource/ibm-plex-mono/500.css';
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
