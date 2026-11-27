<script lang="ts">
  // Ctrl+K: jump to any page or run a common action.
  import { goto } from '$app/navigation';
  import { app } from '$lib/stores/app.svelte';
  import { api, errorMessage } from '$lib/services/api';
  import { toasts } from '$lib/stores/toasts.svelte';
  import Icon from './Icon.svelte';
  import type { IconName } from './Icon.svelte';
  import { ALL_PAGES } from './nav';

  interface Cmd { id: string; label: string; hint: string; icon: IconName; run: () => void | Promise<void> }

  let query = $state('');
  let index = $state(0);
  let dialog: HTMLDialogElement | undefined = $state();
  let input: HTMLInputElement | undefined = $state();

  const commands: Cmd[] = [
    ...ALL_PAGES.map((p) => ({ id: `go:${p.href}`, label: p.label, hint: 'Go to page', icon: p.icon, run: () => goto(p.href) })),
    { id: 'ip', label: 'Check public IP', hint: 'Action · contacts geolocation provider', icon: 'refresh', run: () => app.refreshPublicIp(true) },
    { id: 'match', label: 'Run matchmaking diagnostics', hint: 'Action', icon: 'play', run: () => goto('/matchmaking?run=1') },
    {
      id: 'sdr', label: 'Refresh Valve relay data', hint: 'Action · api.steampowered.com', icon: 'download',
      run: async () => {
        try {
          const s = await api.refreshSdr();
          app.sdrLoaded = s.loaded;
          toasts.push('success', `Valve SDR config revision ${s.revision ?? '?'} loaded.`);
        } catch (e) {
          toasts.push('error', errorMessage(e));
        }
      }
    },
    {
      id: 'sweep', label: 'Measure latency to all Valve POPs', hint: 'Action', icon: 'regions',
      run: async () => {
        try {
          app.recordSweep(await api.pingPops());
          toasts.push('success', 'POP latency measured. See Server regions.');
        } catch (e) {
          toasts.push('error', errorMessage(e));
        }
      }
    },
    { id: 'update', label: 'Check for updates', hint: 'Action · GitHub Releases', icon: 'download', run: () => goto('/settings?check=1#updates') },
    { id: 'record', label: 'Record a match', hint: 'Action', icon: 'history', run: () => goto('/history?new=1') }
  ];

  const filtered = $derived(
    commands.filter((c) => {
      const q = query.trim().toLowerCase();
      return !q || c.label.toLowerCase().includes(q) || c.hint.toLowerCase().includes(q);
    })
  );

  $effect(() => {
    if (!dialog) return;
    if (app.paletteOpen && !dialog.open) {
      query = '';
      index = 0;
      dialog.showModal();
      queueMicrotask(() => input?.focus());
    } else if (!app.paletteOpen && dialog.open) {
      dialog.close();
    }
  });

  async function exec(c: Cmd | undefined) {
    if (!c) return;
    app.paletteOpen = false;
    await c.run();
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === 'ArrowDown') index = Math.min(filtered.length - 1, index + 1);
    else if (e.key === 'ArrowUp') index = Math.max(0, index - 1);
    else if (e.key === 'Enter') void exec(filtered[index]);
    else return;
    e.preventDefault();
  }
</script>

<dialog bind:this={dialog} onclose={() => (app.paletteOpen = false)} aria-label="Command palette">
  <div class="search">
    <Icon name="search" size={15} />
    <input bind:this={input} bind:value={query} oninput={() => (index = 0)} onkeydown={onKey} placeholder="Go to a page or run an action…" aria-label="Command" />
    <kbd>Esc</kbd>
  </div>
  <ul role="listbox">
    {#each filtered as c, i (c.id)}
      <li role="option" aria-selected={i === index}>
        <button class:sel={i === index} onclick={() => exec(c)} onmouseenter={() => (index = i)}>
          <Icon name={c.icon} size={15} /><span class="l">{c.label}</span><span class="h">{c.hint}</span>
        </button>
      </li>
    {:else}
      <li class="none">No matches</li>
    {/each}
  </ul>
</dialog>

<style>
  dialog { margin: 12vh auto auto; padding: 0; width: min(560px, 92vw); background: var(--panel); border: 1px solid var(--line-strong); border-radius: 10px; color: var(--ink-1); box-shadow: 0 30px 90px rgba(0, 0, 0, 0.6); }
  dialog::backdrop { background: rgba(5, 5, 4, 0.6); }
  .search { display: flex; align-items: center; gap: 10px; padding: 0 14px; border-bottom: 1px solid var(--line); color: var(--ink-3); }
  input { border: none; background: transparent; height: 48px; padding: 0; font-size: 14px; box-shadow: none !important; }
  kbd { font: 500 10.5px/1 var(--font-mono); border: 1px solid var(--line-strong); border-radius: 3px; padding: 3px 5px; }
  ul { list-style: none; margin: 0; padding: 6px; max-height: 360px; overflow: auto; }
  button { width: 100%; justify-content: flex-start; border: none; height: 36px; gap: 10px; color: var(--ink-2); }
  button.sel { background: var(--raise); color: var(--ink-1); }
  .l { flex: 1; text-align: left; font-weight: 500; color: inherit; }
  .h { font-size: 11.5px; color: var(--ink-3); font-weight: 400; }
  .none { padding: 14px; color: var(--ink-3); font-size: 12.5px; }
</style>
