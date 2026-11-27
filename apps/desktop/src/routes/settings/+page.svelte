<script lang="ts">
  import { onMount } from 'svelte';
  import { page } from '$app/state';
  import { app } from '$lib/stores/app.svelte';
  import { api, errorMessage } from '$lib/services/api';
  import { toasts } from '$lib/stores/toasts.svelte';
  import type { Settings, UninstallPlan } from '$lib/types/api';
  import PageHeader from '$lib/components/PageHeader.svelte';
  import Section from '$lib/components/Section.svelte';
  import StatusBadge from '$lib/components/StatusBadge.svelte';
  import CommandLine from '$lib/components/CommandLine.svelte';
  import ConfirmationDialog from '$lib/components/ConfirmationDialog.svelte';
  import { bytes, dateTime, relative } from '$lib/utils/format';

  let form = $state<Settings | null>(null);
  let saveState = $state<'idle' | 'saving' | 'saved'>('idle');
  let saveError = $state<string | null>(null);
  let checking = $state(false);
  let installing = $state(false);
  let installed = $state<string | null>(null);
  let updateOpen = $state(false);
  let helperOpen = $state(false);
  let helperBusy = $state(false);
  let uninstallOpen = $state(false);
  let uninstallPlan = $state<UninstallPlan | null>(null);
  let removeData = $state(false);
  let uninstalling = $state(false);
  let active = $state('general');

  const sections = [
    ['general', 'Measurements'],
    ['services', 'External services'],
    ['firewall', 'Firewall safety'],
    ['updates', 'Updates'],
    ['helper', 'Privileged helper'],
    ['system', 'System'],
    ['uninstall', 'Uninstall']
  ] as const;

  $effect(() => {
    if (app.settings && !form) form = { ...app.settings };
  });

  onMount(async () => {
    app.updateStatus = await api.updateStatus().catch(() => app.updateStatus);
    if (page.url.searchParams.get('check') === '1') void check();
    if (page.url.hash) document.querySelector(page.url.hash)?.scrollIntoView();
  });

  let timer: ReturnType<typeof setTimeout> | undefined;
  function changed() {
    saveState = 'saving';
    clearTimeout(timer);
    timer = setTimeout(async () => {
      if (!form) return;
      try {
        await app.saveSettings({ ...form, target_country: form.target_country.toUpperCase() });
        saveError = null;
        saveState = 'saved';
      } catch (e) {
        saveError = errorMessage(e);
        saveState = 'idle';
      }
    }, 500);
  }

  async function check() {
    checking = true;
    try {
      app.updateAvailable = await api.checkUpdate();
      app.updateStatus = await api.updateStatus();
      if (!app.updateAvailable) toasts.push('success', `You are on the latest version (${app.updateStatus.current_version}).`);
    } catch (e) {
      toasts.push('error', errorMessage(e));
    } finally {
      checking = false;
    }
  }

  async function install() {
    installing = true;
    app.updateProgress = { downloaded: 0, total: null, finished: false };
    try {
      installed = await api.installUpdate();
      updateOpen = false;
      app.updateAvailable = null;
    } catch (e) {
      toasts.push('error', errorMessage(e));
    } finally {
      installing = false;
    }
  }

  async function installHelper() {
    helperBusy = true;
    try {
      const info = await api.installHelper();
      if (app.info) app.info = { ...app.info, helper: info };
      helperOpen = false;
      toasts.push('success', 'Helper installed.');
    } catch (e) {
      toasts.push('error', errorMessage(e));
    } finally {
      helperBusy = false;
    }
  }

  async function openUninstall() {
    try {
      uninstallPlan = await api.uninstallPlan();
      uninstallOpen = true;
    } catch (e) {
      toasts.push('error', errorMessage(e));
    }
  }

  async function uninstall() {
    uninstalling = true;
    try {
      await api.uninstallApp(removeData);
    } catch (e) {
      toasts.push('error', errorMessage(e));
      uninstalling = false;
    }
  }

  const us = $derived(app.updateStatus);
  const prog = $derived(app.updateProgress);
  const pctDone = $derived(prog?.total ? Math.min(100, Math.round((prog.downloaded / prog.total) * 100)) : null);
  const helper = $derived(app.info?.helper);
  const deps = $derived(app.info?.dependencies);
</script>

<div class="page">
  <PageHeader title="Settings" description="Stored locally. Changes save automatically.">
    {#snippet meta()}<span class="muted small" aria-live="polite">{saveState === 'saving' ? 'Saving…' : saveState === 'saved' ? 'All changes saved' : ''}</span>{/snippet}
  </PageHeader>
  {#if saveError}<p class="callout bad">{saveError}</p>{/if}
  {#if app.info?.settings_warning}<p class="callout warn">{app.info.settings_warning}</p>{/if}

  <div class="layout">
    <nav class="toc" aria-label="Settings sections">
      {#each sections as [id, label]}
        <a href="#{id}" class:on={active === id} onclick={() => (active = id)}>{label}{#if id === 'updates' && app.updateAvailable}<span class="dot" aria-label="update available"></span>{/if}</a>
      {/each}
    </nav>

    <div class="content">
      {#if form}
        <Section id="general" label="Measurements">
          <div class="rows">
            <label class="srow"><span class="l"><span>Background latency monitor</span><span class="h">Pings one address at a fixed interval for the live chart.</span></span>
              <input type="checkbox" bind:checked={form.monitor_enabled} onchange={changed} /></label>
            <label class="srow"><span class="l"><span>Monitor target</span><span class="h">An IP address.</span></span>
              <input class="mono w" bind:value={form.monitor_target} oninput={changed} /></label>
            <label class="srow"><span class="l"><span>Monitor interval</span><span class="h">15 to 3600 seconds.</span></span>
              <input class="w num" type="number" min="15" max="3600" bind:value={form.monitor_interval_secs} oninput={changed} /></label>
            <label class="srow"><span class="l"><span>Echo requests per ping test</span><span class="h">3 to 50.</span></span>
              <input class="w num" type="number" min="3" max="50" bind:value={form.ping_count} oninput={changed} /></label>
            <label class="srow"><span class="l"><span>Target country</span><span class="h">Default country for diagnostics (ISO code).</span></span>
              <input class="w" bind:value={form.target_country} maxlength="2" oninput={changed} /></label>
          </div>
        </Section>

        <Section id="services" label="External services" description="Besides your own tests, these are the only outbound requests the app makes. No telemetry.">
          <div class="rows">
            <label class="srow"><span class="l"><span>IP geolocation provider</span><span class="h">Receives your IP address when you check your public IP. Results are estimates.</span></span>
              <select class="w" bind:value={form.geolocation_provider} onchange={changed}><option value="ipinfo">ipinfo.io</option><option value="ifconfig_co">ifconfig.co</option><option value="ipapi_co">ipapi.co</option></select></label>
            <label class="srow"><span class="l"><span>Check public IP on launch</span><span class="h">One request to the provider above.</span></span>
              <input type="checkbox" bind:checked={form.check_public_ip_on_startup} onchange={changed} /></label>
            <label class="srow"><span class="l"><span>Refresh Valve relay data every</span><span class="h">Hours; 0 = only when you press Refresh. api.steampowered.com</span></span>
              <input class="w num" type="number" min="0" max="720" bind:value={form.sdr_refresh_hours} oninput={changed} /></label>
            <label class="srow"><span class="l"><span>Check for updates on launch</span><span class="h">One request to GitHub Releases.</span></span>
              <input type="checkbox" bind:checked={form.check_updates_on_startup} onchange={changed} /></label>
          </div>
        </Section>

        <Section id="firewall" label="Firewall safety">
          <div class="rows">
            <label class="srow"><span class="l"><span>Dry-run mode</span><span class="h">Validate and record firewall changes without applying them. Even with this off, every change needs a preview, your confirmation and your password.</span></span>
              <input type="checkbox" bind:checked={form.firewall_dry_run} onchange={changed} /></label>
          </div>
        </Section>
      {/if}

      <Section id="updates" label="Updates">
        {#if us}
          <div class="upd">
            <div class="stack" style="gap:4px">
              <div class="row"><span class="ver mono">v{us.current_version}</span><span class="dim small">{us.install_label}</span></div>
              <span class="muted small">{us.last_checked ? `Checked ${relative(us.last_checked)}` : 'Not checked yet this session'}</span>
            </div>
            <button onclick={check} disabled={checking || installing}>{checking ? 'Checking…' : 'Check for updates'}</button>
          </div>
          {#if installed}
            <div class="callout"><div class="spread"><StatusBadge level="good" label="Version {installed} installed (signature verified)" /><button class="primary" onclick={() => api.restartApp()}>Restart now</button></div></div>
          {:else if app.updateAvailable}
            <div class="avail">
              <div class="spread">
                <div class="stack" style="gap:2px"><h2>Version {app.updateAvailable.version} is available</h2><span class="muted small">{app.updateAvailable.date ? `Released ${dateTime(app.updateAvailable.date)}` : ''}</span></div>
                {#if us.can_self_update}
                  <button class="primary" onclick={() => (updateOpen = true)} disabled={installing}>{installing ? 'Installing…' : 'Download & install'}</button>
                {:else}
                  <a class="btn" href={us.release_page} target="_blank" rel="noreferrer">Open releases</a>
                {/if}
              </div>
              {#if installing}
                <div class="progress" role="progressbar" aria-valuemin="0" aria-valuemax="100" aria-valuenow={pctDone ?? undefined}><span style="width:{pctDone ?? 15}%"></span></div>
                <span class="muted small num">{prog?.finished ? 'Verifying and installing…' : `${bytes(prog?.downloaded ?? 0)}${prog?.total ? ` of ${bytes(prog.total)}` : ''}`}</span>
              {/if}
              {#if app.updateAvailable.notes}<pre class="notes">{app.updateAvailable.notes}</pre>{/if}
            </div>
          {/if}
          {#if us.reason}<p class="callout">{us.reason}</p>{/if}
          <p class="muted small">Releases are signed. The app verifies each download against its built-in public key before installing. AppImages update in place; .deb and .rpm installs ask for your password.</p>
        {/if}
      </Section>

      <Section id="helper" label="Privileged helper" description="A small root program used only for VPN connect and firewall changes.">
        {#if helper}
          <div class="rows">
            <div class="srow"><span class="l"><span>Status</span><span class="h mono">{helper.path ?? 'not installed'}</span></span>
              <StatusBadge level={helper.path && !helper.outdated ? (helper.trusted ? 'good' : 'warning') : 'critical'} label={helper.path ? (helper.outdated ? 'Outdated' : helper.trusted ? `Installed · v${helper.version ?? '?'}` : 'Development build') : 'Not installed'} /></div>
            <div class="srow"><span class="l"><span>Password prompts</span><span class="h">{helper.polkit_agent ? `polkit agent: ${helper.polkit_agent}` : (helper.polkit_agent_hint ?? 'no polkit agent running')}</span></span>
              <StatusBadge level={helper.polkit_agent ? 'good' : 'warning'} label={helper.polkit_agent ? 'Ready' : 'No agent'} /></div>
          </div>
          {#if helper.problem}<p class="callout warn">{helper.problem}</p>{/if}
          {#if helper.can_install}<button class="primary" onclick={() => (helperOpen = true)}>{helper.outdated || helper.version_mismatch ? 'Update helper' : 'Install helper'}</button>{/if}
        {/if}
      </Section>

      <Section id="system" label="System">
        {#if deps}
          <p class="dim small">{deps.distro.name} · {app.info?.userns_available ? 'firewall previews validated locally' : 'local firewall validation unavailable'}</p>
          {#if deps.install_command}<CommandLine cmd={deps.install_command} />{/if}
          <table>
            <thead><tr><th>Tool</th><th>Status</th><th>Used for</th><th>Package</th></tr></thead>
            <tbody>
              {#each deps.tools as t}
                <tr><td class="mono">{t.binary}</td><td><StatusBadge level={t.installed ? 'good' : t.required ? 'critical' : 'warning'} label={t.installed ? 'Installed' : t.required ? 'Missing' : 'Optional'} quiet={t.installed} /></td><td class="dim">{t.purpose}</td><td class="mono muted">{t.package}</td></tr>
              {/each}
            </tbody>
          </table>
          <p class="muted small">Data: <span class="mono">{app.info?.paths.data_dir}</span></p>
        {/if}
      </Section>

      <Section id="uninstall" label="Uninstall">
        <div class="spread">
          <p class="dim small" style="max-width:560px">Removes the app the same way it was installed. Package uninstalls also remove the app's firewall table and stop tunnels it started.</p>
          <button class="danger" onclick={openUninstall}>Uninstall…</button>
        </div>
      </Section>
    </div>
  </div>
</div>

<ConfirmationDialog bind:open={updateOpen} title="Install version {app.updateAvailable?.version}" confirmLabel={us?.install_kind === 'app_image' ? 'Download & install' : 'Download & authenticate'} busy={installing} onconfirm={install}>
  <p>The release is downloaded from GitHub and its signature is checked before anything is replaced.</p>
  {#if us?.install_kind === 'deb' || us?.install_kind === 'rpm'}<p class="muted small">Installing a {us.install_kind === 'deb' ? '.deb' : '.rpm'} package needs your administrator password.</p>{/if}
  {#if installing}<div class="progress"><span style="width:{pctDone ?? 15}%"></span></div>{/if}
</ConfirmationDialog>

<ConfirmationDialog bind:open={helperOpen} title="Install privileged helper" confirmLabel="Authenticate & install" busy={helperBusy} onconfirm={installHelper}>
  <p>Copies the helper bundled with this app to <code>/usr/local/lib/wraithcs2/</code>, owned by root. It only manages the <code>inet wraithcs2</code> firewall table and WireGuard profiles you import.</p>
</ConfirmationDialog>

<ConfirmationDialog bind:open={uninstallOpen} title="Uninstall WraithCs2-Server-Picker" confirmLabel="Uninstall and quit" danger busy={uninstalling} disabled={!uninstallPlan?.supported} onconfirm={uninstall}>
  {#if uninstallPlan}
    {#if uninstallPlan.supported}
      <p>This will run:</p>
      {#each uninstallPlan.commands as c}<code class="cmd">{c}</code>{/each}
      <label class="check"><input type="checkbox" bind:checked={removeData} /><span>Also delete my settings, history and imported VPN profiles<br /><span class="muted small mono">{uninstallPlan.data_dirs.join('  ')}</span></span></label>
      <p class="muted small">Disconnect VPN profiles first. The app quits when done.</p>
    {:else}
      <p class="callout">{uninstallPlan.note}</p>
    {/if}
  {/if}
</ConfirmationDialog>

<style>
  .layout { display: grid; grid-template-columns: 180px minmax(0, 1fr); gap: var(--s6); align-items: start; }
  .toc { position: sticky; top: 88px; display: flex; flex-direction: column; gap: 1px; }
  .toc a { text-decoration: none; color: var(--ink-2); font-size: 13px; padding: 6px 10px; border-radius: var(--r); display: flex; align-items: center; justify-content: space-between; }
  .toc a:hover { color: var(--ink-1); background: var(--panel); }
  .toc a.on { color: var(--ink-1); background: var(--raise); }
  .dot { width: 6px; height: 6px; border-radius: 50%; background: var(--accent); }
  .content { display: flex; flex-direction: column; gap: var(--s7); max-width: 820px; }
  .rows { display: flex; flex-direction: column; }
  .srow { display: flex; align-items: center; justify-content: space-between; gap: var(--s5); padding: 12px 0; border-top: 1px solid var(--line); cursor: default; }
  .srow:first-child { border-top: none; padding-top: 0; }
  .l { display: flex; flex-direction: column; gap: 2px; min-width: 0; }
  .l > span:first-child { color: var(--ink-1); }
  .h { font-size: 12px; color: var(--ink-3); overflow-wrap: anywhere; }
  .w { width: 200px; flex-shrink: 0; }
  .upd { display: flex; justify-content: space-between; align-items: center; gap: var(--s4); }
  .ver { font-size: 18px; color: var(--ink-1); }
  .avail { display: flex; flex-direction: column; gap: 12px; padding: var(--s4) var(--s5); border: 1px solid var(--line-strong); border-radius: 8px; background: var(--panel); margin-top: var(--s4); }
  .notes { font: 400 12.5px/1.6 var(--font-sans); white-space: pre-wrap; color: var(--ink-2); margin: 0; max-height: 240px; overflow: auto; border-top: 1px solid var(--line); padding-top: 12px; }
  .progress { height: 4px; background: var(--line); border-radius: 4px; overflow: hidden; }
  .progress span { display: block; height: 100%; background: var(--ink-1); transition: width 200ms var(--ease); }
  .cmd { display: block; background: var(--bg); border: 1px solid var(--line); border-radius: var(--r); padding: 8px 10px; }
  .content :global(section) + :global(section) { padding-top: 0; }
  @media (max-width: 1000px) { .layout { grid-template-columns: 1fr; } .toc { position: static; flex-direction: row; flex-wrap: wrap; } }
</style>
