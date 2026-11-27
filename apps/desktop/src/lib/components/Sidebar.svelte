<script lang="ts">
  import { page } from '$app/state';
  import { app } from '$lib/stores/app.svelte';
  import Icon from './Icon.svelte';
  import { NAV, SETTINGS } from './nav';
  const groups = ['Monitor', 'Control', 'Records'] as const;
  const active = (href: string) => (href === '/' ? page.url.pathname === '/' : page.url.pathname.startsWith(href));
  const shortcut = (href: string) => [...NAV, SETTINGS].findIndex((n) => n.href === href) + 1;
</script>

<nav aria-label="Main">
  <a class="brand" href="/" aria-label="WraithCs2 Server Picker, overview">
    <span class="mark" aria-hidden="true">
      <svg viewBox="0 0 24 24" width="18" height="18"><circle cx="12" cy="12" r="8.5" fill="none" stroke="currentColor" stroke-width="1.6"/><circle cx="12" cy="12" r="2" fill="currentColor"/><path d="M12 1.5v5M12 17.5v5M1.5 12h5M17.5 12h5" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"/></svg>
    </span>
    <span class="wordmark"><span>WraithCs2</span><span class="sub">server picker</span></span>
  </a>

  {#each groups as g}
    <div class="group">
      <div class="eyebrow gl">{g}</div>
      <ul>
        {#each NAV.filter((n) => n.group === g) as item}
          <li>
            <a href={item.href} class:active={active(item.href)} aria-current={active(item.href) ? 'page' : undefined} title="{item.label} (Ctrl+{shortcut(item.href)})">
              <Icon name={item.icon} /><span>{item.label}</span>
            </a>
          </li>
        {/each}
      </ul>
    </div>
  {/each}

  <div class="foot">
    {#if app.updateAvailable}
      <a class="update" href="/settings#updates"><Icon name="download" size={14} /><span>Update {app.updateAvailable.version}</span></a>
    {/if}
    <a href={SETTINGS.href} class:active={active(SETTINGS.href)} aria-current={active(SETTINGS.href) ? 'page' : undefined}><Icon name="settings" /><span>Settings</span></a>
    <button class="palette" onclick={() => (app.paletteOpen = true)}>
      <Icon name="search" size={14} /><span>Search</span><kbd>Ctrl K</kbd>
    </button>
    <div class="ver mono">v{app.updateStatus?.current_version ?? app.info?.version ?? '—'}</div>
  </div>
</nav>

<style>
  nav { width: 216px; flex-shrink: 0; display: flex; flex-direction: column; gap: var(--s5); padding: var(--s4) var(--s3); border-right: 1px solid var(--line); background: var(--bg); }
  .brand { display: flex; align-items: center; gap: 10px; padding: 4px 8px; text-decoration: none; }
  .mark { width: 30px; height: 30px; display: grid; place-items: center; border: 1px solid var(--line-strong); border-radius: 7px; color: var(--ink-1); }
  .wordmark { display: flex; flex-direction: column; line-height: 1.15; font-weight: 600; letter-spacing: -0.01em; }
  .sub { font: 500 10.5px/1.2 var(--font-mono); color: var(--ink-3); letter-spacing: 0.06em; text-transform: uppercase; }
  .group { display: flex; flex-direction: column; gap: 6px; }
  .gl { padding: 0 10px; font-size: 10px; }
  ul { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 1px; }
  a:not(.brand) { display: flex; align-items: center; gap: 10px; height: 32px; padding: 0 10px; border-radius: var(--r); color: var(--ink-2); text-decoration: none; font-size: 13px; position: relative; }
  a:not(.brand):hover { color: var(--ink-1); background: var(--panel); }
  a.active { color: var(--ink-1); background: var(--raise); }
  a.active::before { content: ''; position: absolute; left: -12px; top: 8px; bottom: 8px; width: 2px; border-radius: 2px; background: var(--ink-1); }
  .foot { margin-top: auto; display: flex; flex-direction: column; gap: 4px; }
  .update { color: var(--ink-1) !important; border: 1px solid var(--line-strong); }
  .palette { justify-content: flex-start; height: 32px; color: var(--ink-3); border-color: var(--line); gap: 8px; }
  .palette span { flex: 1; text-align: left; }
  kbd { font: 500 10.5px/1 var(--font-mono); color: var(--ink-3); border: 1px solid var(--line-strong); border-radius: 3px; padding: 3px 5px; }
  .ver { color: var(--ink-3); font-size: 11px; padding: 4px 10px 0; }
</style>
