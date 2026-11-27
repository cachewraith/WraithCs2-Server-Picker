<script lang="ts">
  import { page } from '$app/state';
  import Icon from './Icon.svelte';
  const items = [
    { href: '/', label: 'Dashboard', icon: 'dashboard' },
    { href: '/matchmaking', label: 'Matchmaking', icon: 'match' },
    { href: '/regions', label: 'Server Regions', icon: 'regions' },
    { href: '/diagnostics', label: 'Network Diagnostics', icon: 'diagnostics' },
    { href: '/vpn', label: 'VPN Profiles', icon: 'vpn' },
    { href: '/firewall', label: 'Firewall', icon: 'firewall' },
    { href: '/history', label: 'Match History', icon: 'history' },
    { href: '/settings', label: 'Settings', icon: 'settings' }
  ] as const;
  const active = (href: string) => (href === '/' ? page.url.pathname === '/' : page.url.pathname.startsWith(href));
</script>

<nav aria-label="Main">
  <div class="brand">
    <div class="name">WraithCs2</div>
    <div class="sub">Server Picker</div>
  </div>
  <ul>
    {#each items as item}
      <li>
        <a href={item.href} class:active={active(item.href)} aria-current={active(item.href) ? 'page' : undefined}>
          <Icon name={item.icon} />
          <span>{item.label}</span>
        </a>
      </li>
    {/each}
  </ul>
  <div class="foot muted small">Diagnostics only. No game modification.</div>
</nav>

<style>
  nav {
    width: 220px; flex-shrink: 0; background: var(--surface-1); border-right: 1px solid var(--border);
    display: flex; flex-direction: column; padding: var(--space-4) var(--space-2);
  }
  .brand { padding: 0 var(--space-3) var(--space-5); }
  .name { font-weight: 700; font-size: 16px; letter-spacing: 0.02em; }
  .sub { color: var(--text-3); font-size: 12px; }
  ul { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 2px; }
  a {
    display: flex; align-items: center; gap: 10px; padding: 8px 12px; border-radius: 6px;
    color: var(--text-2); text-decoration: none;
  }
  a:hover { background: var(--surface-2); color: var(--text-1); }
  a.active { background: var(--accent-weak); color: var(--text-1); box-shadow: inset 2px 0 0 var(--accent); }
  .foot { margin-top: auto; padding: var(--space-3); }
</style>
