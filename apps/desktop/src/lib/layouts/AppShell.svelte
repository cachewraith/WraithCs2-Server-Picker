<script lang="ts">
  import type { Snippet } from 'svelte';
  import { goto } from '$app/navigation';
  import { app } from '$lib/stores/app.svelte';
  import Sidebar from '$lib/components/Sidebar.svelte';
  import TopBar from '$lib/components/TopBar.svelte';
  import ToastNotification from '$lib/components/ToastNotification.svelte';
  import CommandPalette from '$lib/components/CommandPalette.svelte';
  import { ALL_PAGES } from '$lib/components/nav';
  let { children }: { children: Snippet } = $props();

  function onKey(e: KeyboardEvent) {
    if (!(e.ctrlKey || e.metaKey) || e.altKey) return;
    if (e.key.toLowerCase() === 'k') {
      e.preventDefault();
      app.paletteOpen = !app.paletteOpen;
      return;
    }
    const n = Number(e.key);
    const target = Number.isInteger(n) && n >= 1 ? ALL_PAGES[n - 1] : undefined;
    if (target) {
      e.preventDefault();
      void goto(target.href);
    }
  }
</script>

<svelte:window onkeydown={onKey} />

<div class="shell">
  <Sidebar />
  <div class="main">
    <TopBar />
    <main>{@render children()}</main>
  </div>
</div>
<CommandPalette />
<ToastNotification />

<style>
  .shell { display: flex; height: 100vh; overflow: hidden; }
  .main { flex: 1; display: flex; flex-direction: column; min-width: 0; overflow: auto; }
  main { flex: 1; }
</style>
