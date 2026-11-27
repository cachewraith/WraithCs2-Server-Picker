<script lang="ts">
  // Status is never conveyed by color alone: every badge has an icon and a label.
  import Icon from './Icon.svelte';
  type Level = 'good' | 'warning' | 'serious' | 'critical' | 'unknown' | 'info' | 'pass' | 'warn' | 'fail' | 'skip';
  let { level, label }: { level: Level; label?: string } = $props();
  const norm = $derived(
    ({ pass: 'good', warn: 'warning', fail: 'critical', skip: 'unknown' } as Record<string, string>)[level] ?? level
  );
  const icon = $derived(
    norm === 'good' ? 'check' : norm === 'critical' ? 'cross' : norm === 'warning' || norm === 'serious' ? 'warn' : norm === 'info' ? 'info' : 'minus'
  ) as 'check' | 'cross' | 'warn' | 'info' | 'minus';
  const text = $derived(
    label ?? ({ good: 'OK', warning: 'Warning', serious: 'Degraded', critical: 'Failed', unknown: 'Unknown', info: 'Info' } as Record<string, string>)[norm] ?? norm
  );
</script>

<span class="badge {norm}"><Icon name={icon} size={13} /><span>{text}</span></span>

<style>
  .badge {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: 12px;
    padding: 2px 8px 2px 6px;
    border-radius: 999px;
    border: 1px solid var(--border-strong);
    color: var(--text-1);
    white-space: nowrap;
    background: var(--surface-2);
  }
  .good :global(svg) { color: var(--good); }
  .warning :global(svg) { color: var(--warning); }
  .serious :global(svg) { color: var(--serious); }
  .critical :global(svg) { color: var(--critical); }
  .unknown :global(svg), .info :global(svg) { color: var(--text-3); }
  .good { border-color: rgba(12, 163, 12, 0.45); }
  .warning { border-color: rgba(250, 178, 25, 0.45); }
  .serious { border-color: rgba(236, 131, 90, 0.45); }
  .critical { border-color: rgba(208, 59, 59, 0.55); }
</style>
