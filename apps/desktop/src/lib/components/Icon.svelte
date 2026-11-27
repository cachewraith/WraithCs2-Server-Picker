<script lang="ts">
  // Minimal 1.6px stroke icon set (no icon font, no emoji).
  export type IconName =
    | 'overview' | 'match' | 'regions' | 'diagnostics' | 'vpn' | 'firewall' | 'history' | 'settings'
    | 'check' | 'warn' | 'cross' | 'info' | 'minus' | 'refresh' | 'close' | 'search' | 'copy'
    | 'download' | 'arrow-right' | 'chevron' | 'command' | 'external' | 'play' | 'lock';
  let { name, size = 16 }: { name: IconName; size?: number } = $props();
  const paths: Record<IconName, string> = {
    overview: 'M4 4h7v7H4zM13 4h7v4h-7zM13 10h7v10h-7zM4 13h7v7H4z',
    match: 'M5 12a7 7 0 1 0 14 0 7 7 0 1 0-14 0M12 9v3l2 2M12 2v2M12 20v2M2 12h2M20 12h2',
    regions: 'M12 21s-7-6.2-7-11a7 7 0 0 1 14 0c0 4.8-7 11-7 11zM12 12.5a2.5 2.5 0 1 0 0-5 2.5 2.5 0 0 0 0 5z',
    diagnostics: 'M3 12h4l3-7 4 14 3-7h4',
    vpn: 'M12 3l8 3v6c0 4.8-3.4 8-8 9-4.6-1-8-4.2-8-9V6zM9 12l2 2 4-4',
    firewall: 'M4 5h16v14H4zM4 10h16M4 15h16M9 5v5M15 10v5M9 15v4',
    history: 'M4 12a8 8 0 1 0 2.4-5.7L4 8.6M4 4v4.6h4.6M12 8v4l3 2',
    settings: 'M4 7h10M18 7h2M4 17h4M12 17h8M14 4v6M8 14v6',
    check: 'M5 12.5l4.5 4.5L19 7',
    warn: 'M12 4l9 16H3zM12 10v4.5M12 17.5v.5',
    cross: 'M6 6l12 12M18 6L6 18',
    info: 'M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM12 11v6M12 7.5v.5',
    minus: 'M6 12h12',
    refresh: 'M20 11a8 8 0 0 0-14.9-3M4 4v4h4M4 13a8 8 0 0 0 14.9 3M20 20v-4h-4',
    close: 'M6 6l12 12M18 6L6 18',
    search: 'M11 18a7 7 0 1 0 0-14 7 7 0 0 0 0 14zM20 20l-4-4',
    copy: 'M9 9h11v11H9zM5 15V4h11',
    download: 'M12 4v11M7 10l5 5 5-5M5 20h14',
    'arrow-right': 'M5 12h14M13 6l6 6-6 6',
    chevron: 'M9 6l6 6-6 6',
    command: 'M9 6a3 3 0 1 0-3 3h12a3 3 0 1 0-3-3v12a3 3 0 1 0 3-3H6a3 3 0 1 0 3 3z',
    external: 'M14 4h6v6M20 4l-9 9M18 14v6H4V6h6',
    play: 'M7 5v14l12-7z',
    lock: 'M6 11h12v9H6zM8.5 11V8a3.5 3.5 0 0 1 7 0v3'
  };
</script>

<svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6"
  stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" style="flex-shrink:0">
  <path d={paths[name]} />
</svg>
