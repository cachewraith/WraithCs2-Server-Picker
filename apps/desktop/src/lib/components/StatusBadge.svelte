<script lang="ts">
  // Inline status mark: shape-coded glyph + text label (never color alone).
  import Icon from './Icon.svelte';
  type Level = 'good' | 'warning' | 'serious' | 'critical' | 'unknown' | 'info' | 'pass' | 'warn' | 'fail' | 'skip';
  let { level, label, quiet = false }: { level: Level; label?: string; quiet?: boolean } = $props();
  const norm = $derived(({ pass: 'good', warn: 'warning', fail: 'critical', skip: 'unknown' } as Record<string, string>)[level] ?? level);
  const icon = $derived(
    (norm === 'good' ? 'check' : norm === 'critical' ? 'cross' : norm === 'warning' || norm === 'serious' ? 'warn' : norm === 'info' ? 'info' : 'minus') as
      'check' | 'cross' | 'warn' | 'info' | 'minus'
  );
  const text = $derived(label ?? ({ good: 'OK', warning: 'Warning', serious: 'Degraded', critical: 'Failed', unknown: 'Unknown', info: 'Info' } as Record<string, string>)[norm] ?? norm);
</script>

<span class="st {norm}" class:quiet><span class="g"><Icon name={icon} size={12} /></span><span class="t">{text}</span></span>

<style>
  .st { display: inline-flex; align-items: center; gap: 6px; font-size: 12.5px; color: var(--ink-1); white-space: nowrap; }
  .quiet { color: var(--ink-2); }
  .g { display: inline-grid; place-items: center; width: 16px; height: 16px; border-radius: 4px; background: var(--raise-2); }
  .good .g { color: var(--good); background: rgba(12, 163, 12, 0.14); }
  .warning .g { color: var(--warning); background: rgba(250, 178, 25, 0.13); }
  .serious .g { color: var(--serious); background: rgba(236, 131, 90, 0.14); }
  .critical .g { color: var(--critical); background: rgba(208, 59, 59, 0.16); }
  .unknown .g, .info .g { color: var(--ink-3); }
</style>
