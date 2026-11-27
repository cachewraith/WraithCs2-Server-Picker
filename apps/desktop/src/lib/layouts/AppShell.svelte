<script lang="ts">
  import type { Snippet } from 'svelte';
  import Sidebar from '$lib/components/Sidebar.svelte';
  import TopBar from '$lib/components/TopBar.svelte';
  import ToastNotification from '$lib/components/ToastNotification.svelte';
  let { children }: { children: Snippet } = $props();
</script>

<div class="shell">
  <Sidebar />
  <div class="main">
    <TopBar />
    <main>{@render children()}</main>
  </div>
</div>
<ToastNotification />

<style>
  .shell { display: flex; height: 100vh; overflow: hidden; }
  .main { flex: 1; display: flex; flex-direction: column; min-width: 0; overflow: auto; }
  main { flex: 1; }
</style>
