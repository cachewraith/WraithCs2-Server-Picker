<script lang="ts">
  // Setup checklist with direct fixes. Collapses to one line when complete.
  import { goto } from '$app/navigation';
  import { app, type ReadinessItem } from '$lib/stores/app.svelte';
  import { api, errorMessage } from '$lib/services/api';
  import { toasts } from '$lib/stores/toasts.svelte';
  import StatusBadge from './StatusBadge.svelte';
  import CommandLine from './CommandLine.svelte';
  import ConfirmationDialog from './ConfirmationDialog.svelte';

  let busy = $state<string | null>(null);
  let helperOpen = $state(false);
  let expanded = $state<string | null>(null);

  const items = $derived(app.readiness);
  const pending = $derived(items.filter((i) => !i.ok));
  const required = $derived(pending.filter((i) => !i.optional));

  async function refreshSdr() {
    busy = 'sdr';
    try {
      const s = await api.refreshSdr();
      app.sdrLoaded = s.loaded;
      toasts.push('success', `Valve relay data loaded (revision ${s.revision ?? '?'}).`);
    } catch (e) {
      toasts.push('error', errorMessage(e));
    } finally {
      busy = null;
    }
  }

  async function installHelper() {
    busy = 'helper';
    try {
      const info = await api.installHelper();
      if (app.info) app.info = { ...app.info, helper: info };
      helperOpen = false;
      toasts.push('success', `Helper ${info.version ?? ''} installed to /usr/local/lib/wraithcs2.`);
    } catch (e) {
      toasts.push('error', errorMessage(e));
    } finally {
      busy = null;
    }
  }

  function fix(i: ReadinessItem) {
    if (i.id === 'sdr') return void refreshSdr();
    if (i.id === 'vpn') return void goto('/vpn');
    if (i.id === 'baseline') return void goto('/matchmaking?profile=direct');
    if (i.id === 'helper' && app.info?.helper.can_install) return void (helperOpen = true);
    expanded = expanded === i.id ? null : i.id;
  }

  const fixLabel = (i: ReadinessItem) =>
    ({ sdr: 'Download', vpn: 'Import', baseline: 'Measure', helper: app.info?.helper.can_install ? (app.info.helper.outdated ? 'Update' : 'Install') : 'How to fix', tools: 'How to fix', polkit: 'How to fix' })[i.id];
</script>

<div class="ready">
  <div class="spread head">
    <div class="row">
      <span class="eyebrow">Setup</span>
      {#if pending.length === 0}
        <StatusBadge level="good" label="Everything is ready" />
      {:else}
        <span class="dim small">{items.length - pending.length} of {items.length} ready{required.length ? ` · ${required.length} needed for diagnostics` : ''}</span>
      {/if}
    </div>
  </div>
  {#if pending.length}
    <ul>
      {#each items as i (i.id)}
        <li class:done={i.ok}>
          <StatusBadge level={i.ok ? 'good' : i.optional ? 'unknown' : 'warning'} label={i.label} quiet={i.ok} />
          <span class="detail">{i.detail}{!i.ok && i.optional ? ' · optional' : ''}</span>
          {#if !i.ok}
            <button class="sm" onclick={() => fix(i)} disabled={busy === i.id}>{busy === i.id ? 'Working…' : fixLabel(i)}</button>
          {:else}
            <span class="none"></span>
          {/if}
        </li>
        {#if expanded === i.id && !i.ok}
          <li class="howto">
            {#if i.id === 'tools' && app.info?.dependencies.install_command}
              <CommandLine cmd={app.info.dependencies.install_command} />
            {:else if i.id === 'polkit'}
              <p>{app.info?.helper.polkit_agent_hint ?? 'Start a polkit authentication agent with your desktop session.'}</p>
              <p class="muted small">Needed only for VPN connect and firewall changes. Diagnostics work without it.</p>
            {:else if i.id === 'helper'}
              <p>Install the .deb or .rpm release (it includes the helper), or from a source checkout run:</p>
              <CommandLine cmd="./scripts/install-helper.sh" />
            {:else}
              <p class="muted">See Settings → System for details.</p>
            {/if}
          </li>
        {/if}
      {/each}
    </ul>
  {/if}
</div>

<ConfirmationDialog bind:open={helperOpen} title={app.info?.helper.outdated ? 'Update privileged helper' : 'Install privileged helper'} confirmLabel="Authenticate & install" busy={busy === 'helper'} onconfirm={installHelper}>
  <p>Copies the helper bundled with this app to <code>/usr/local/lib/wraithcs2/wraithcs2-helper</code>, owned by root. It is a small program that can only manage the <code>inet wraithcs2</code> firewall table and WireGuard profiles you import.</p>
  <p class="muted small">You will be asked for an administrator password. Remove it any time from Settings → Uninstall.</p>
</ConfirmationDialog>

<style>
  .ready { display: flex; flex-direction: column; gap: 10px; }
  ul { list-style: none; margin: 0; padding: 0; display: grid; grid-template-columns: minmax(170px, auto) 1fr auto; column-gap: 16px; }
  li { display: contents; }
  li > :global(*) { padding: 8px 0; border-top: 1px solid var(--line); }
  li.done > :global(*) { opacity: 0.75; }
  .detail { color: var(--ink-2); font-size: 12.5px; align-self: center; }
  .none { min-height: 1px; }
  li > button { align-self: center; justify-self: end; border-top: 1px solid var(--line); border-radius: var(--r); margin: 4px 0; padding: 0 9px; }
  li.howto { display: block; grid-column: 1 / -1; padding: 2px 0 12px; }
  li.howto > :global(*) { border-top: none; padding: 0; }
  .howto p { margin-bottom: 6px; color: var(--ink-2); font-size: 12.5px; }
</style>
