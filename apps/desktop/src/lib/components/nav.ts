// Navigation model shared by the rail, the command palette and shortcuts.
import type { IconName } from './Icon.svelte';

export interface NavItem {
  href: string;
  label: string;
  icon: IconName;
  group: 'Monitor' | 'Control' | 'Records';
}

export const NAV: NavItem[] = [
  { href: '/', label: 'Overview', icon: 'overview', group: 'Monitor' },
  { href: '/matchmaking', label: 'Matchmaking', icon: 'match', group: 'Monitor' },
  { href: '/regions', label: 'Server regions', icon: 'regions', group: 'Monitor' },
  { href: '/diagnostics', label: 'Diagnostics', icon: 'diagnostics', group: 'Monitor' },
  { href: '/vpn', label: 'VPN profiles', icon: 'vpn', group: 'Control' },
  { href: '/firewall', label: 'Firewall', icon: 'firewall', group: 'Control' },
  { href: '/history', label: 'Match history', icon: 'history', group: 'Records' }
];

export const SETTINGS: NavItem = { href: '/settings', label: 'Settings', icon: 'settings', group: 'Records' };
export const ALL_PAGES: NavItem[] = [...NAV, SETTINGS];
