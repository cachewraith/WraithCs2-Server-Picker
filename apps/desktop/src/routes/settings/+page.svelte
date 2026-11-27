<script lang="ts">
  import { app } from '$lib/stores/app.svelte';
  import { errorMessage } from '$lib/services/api';
  import { toasts } from '$lib/stores/toasts.svelte';
  import type { Settings } from '$lib/types/api';
  import Panel from '$lib/components/Panel.svelte';
  import StatusBadge from '$lib/components/StatusBadge.svelte';
  import AsyncState from '$lib/components/AsyncState.svelte';

  let form = $state<Settings | null>(null);
  let saving = $state(false);
  $effect(() => {
    if (app.settings && !form) form = { ...app.settings };
  });

  async function save() {
    if (!form) return;
    saving = true;
    try {
      await app.saveSettings({ ...form, target_country: form.target_country.toUpperCase() });
      toasts.push('success', 'Settings saved.');
    } catch (e) {
      toasts.push('error', errorMessage(e));
    } finally {
      saving = false;
    }
  }
</script>

<div class="page">
  <div class="page-header">
    <div><h1>Settings</h1><p>Stored locally in <span class="mono">{app.info?.paths.config_dir ?? '~/.config/wraithcs2'}/settings.json</span>.</p></div>
  </div>

  <AsyncState error={app.infoError} />
  {#if form}
    <form class="grid cols-2" onsubmit={(e) => { e.preventDefault(); void save(); }}>
      <Panel title="Measurements">
        <div class="fields">
          <label class="inline"><input type="checkbox" bind:checked={form.monitor_enabled} /> Background latency monitor</label>
          <label>Monitor target (IP)<input bind:value={form.monitor_target} class="mono" /></label>
          <label>Monitor interval (seconds, 15–3600)<input type="number" min="15" max="3600" bind:value={form.monitor_interval_secs} /></label>
          <label>Echo requests per ping test (3–50)<input type="number" min="3" max="50" bind:value={form.ping_count} /></label>
          <label>Target country for diagnostics (ISO code)<input bind:value={form.target_country} maxlength="2" /></label>
        </div>
      </Panel>
      <Panel title="External services">
        <div class="fields">
          <label>IP geolocation provider
            <select bind:value={form.geolocation_provider}>
              <option value="ipinfo">ipinfo.io</option><option value="ifconfig_co">ifconfig.co</option><option value="ipapi_co">ipapi.co</option>
            </select>
          </label>
          <label class="inline"><input type="checkbox" bind:checked={form.check_public_ip_on_startup} /> Check public IP when the app opens</label>
          <label>Refresh Valve SDR config every (hours, 0 = manual only)<input type="number" min="0" max="720" bind:value={form.sdr_refresh_hours} /></label>
          <p class="muted small">These are the only outbound requests the app makes besides your own diagnostics: the geolocation provider above (HTTPS, reveals your IP to it) and api.steampowered.com for the SDR config. No telemetry.</p>
        </div>
      </Panel>
      <Panel title="Firewall safety">
        <div class="fields">
          <label class="inline"><input type="checkbox" bind:checked={form.firewall_dry_run} /> Dry-run mode: validate and record firewall changes without applying them</label>
          <p class="muted small">Even with dry-run off, every change needs a preview, your confirmation, and polkit authentication.</p>
        </div>
      </Panel>
      <div class="row" style="align-self:end"><button class="primary" type="submit" disabled={saving}>{saving ? 'Saving…' : 'Save settings'}</button></div>
    </form>
  {/if}

  {#if app.info}
    <Panel title="Privileged helper">
      <div class="fields">
        <StatusBadge level={app.info.helper.trusted ? 'good' : app.info.helper.development ? 'warning' : 'critical'}
          label={app.info.helper.trusted ? 'Installed (root-owned)' : app.info.helper.development ? 'Development helper (user-owned build output)' : 'Not available'} />
        {#if app.info.helper.path}<span class="mono small">{app.info.helper.path}</span>{/if}
        {#if app.info.helper.problem}<p class="note">{app.info.helper.problem}</p>{/if}
        <p class="small secondary">polkit agent: {app.info.helper.polkit_agent ?? 'none detected'} · pkexec: {app.info.helper.pkexec_available ? 'installed' : 'missing'} · unprivileged nft validation: {app.info.userns_available ? 'available' : 'unavailable'}</p>
      </div>
    </Panel>
    <Panel title="System dependencies">
      <table>
        <thead><tr><th>Tool</th><th>Status</th><th>Used for</th><th>Arch package</th></tr></thead>
        <tbody>
          {#each app.info.dependencies.tools as t}
            <tr>
              <td class="mono">{t.binary}</td>
              <td><StatusBadge level={t.installed ? 'good' : t.required ? 'critical' : 'warning'} label={t.installed ? 'installed' : t.required ? 'missing (required)' : 'missing (optional)'} /></td>
              <td class="secondary">{t.purpose}</td>
              <td class="mono">{t.installed ? '' : `sudo pacman -S ${t.arch_package}`}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    </Panel>
    <Panel title="About">
      <p>WraithCs2-Server-Picker {app.info.version}. Data: <span class="mono">{app.info.paths.data_dir}</span> · cache: <span class="mono">{app.info.paths.cache_dir}</span></p>
      <p class="muted small" style="margin-top:6px">Network diagnostics and configuration only. Does not modify CS2, read game memory or alter game traffic.</p>
    </Panel>
  {/if}
</div>

<style>
  .fields { display: flex; flex-direction: column; gap: 10px; align-items: flex-start; }
  .fields label:not(.inline) { width: 100%; }
</style>
