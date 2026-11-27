<script lang="ts">
  import { onMount } from 'svelte';
  import { open as openDialog } from '@tauri-apps/plugin-dialog';
  import { api, errorMessage } from '$lib/services/api';
  import { app } from '$lib/stores/app.svelte';
  import { toasts } from '$lib/stores/toasts.svelte';
  import type { ConnectPreview, VpnVerification, WgStatus } from '$lib/types/api';
  import PageHeader from '$lib/components/PageHeader.svelte';
  import Section from '$lib/components/Section.svelte';
  import AsyncState from '$lib/components/AsyncState.svelte';
  import VPNProfileCard from '$lib/components/VPNProfileCard.svelte';
  import ConfirmationDialog from '$lib/components/ConfirmationDialog.svelte';
  import StatusBadge from '$lib/components/StatusBadge.svelte';
  import { bytes, ms, pct, relative } from '$lib/utils/format';

  let loading = $state(true);
  let error = $state<string | null>(null);
  let adding = $state(false);
  let src = $state('');
  let name = $state('');
  let iface = $state('');
  let provider = $state('');
  let country = $state('RU');
  let importing = $state(false);
  let connectOpen = $state(false);
  let preview = $state<ConnectPreview | null>(null);
  let busy = $state(false);
  let logs = $state<Record<number, string>>({});
  let verifications = $state<Record<number, VpnVerification>>({});
  let peers = $state<Record<number, WgStatus>>({});
  let disconnectId = $state<number | null>(null);
  let disconnectOpen = $state(false);
  let deleteId = $state<number | null>(null);
  let deleteOpen = $state(false);
  let deleteFile = $state(true);
  let editOpen = $state(false);
  let edit = $state({ id: 0, name: '', provider: '', expected_country: '', notes: '' });

  async function load() {
    try {
      app.vpnProfiles = await api.vpnProfiles();
      error = null;
    } catch (e) {
      error = errorMessage(e);
    } finally {
      loading = false;
    }
  }
  onMount(load);

  async function pick() {
    const f = await openDialog({ multiple: false, directory: false, filters: [{ name: 'WireGuard configuration', extensions: ['conf'] }] });
    if (typeof f !== 'string') return;
    src = f;
    const stem = (f.split('/').pop() ?? '').replace(/\.conf$/, '');
    const clean = stem.replace(/[^A-Za-z0-9_=+.-]/g, '').replace(/^-+/, '');
    iface = iface || (clean ? `wr-${clean}`.slice(0, 15) : 'wraith-vpn');
    name = name || stem || 'WireGuard profile';
  }

  async function doImport() {
    importing = true;
    try {
      await api.importVpn({ source_path: src, name, interface_name: iface, provider: provider || null, expected_country: country || null, notes: null });
      toasts.push('success', `Imported "${name}". Your original file was not changed.`);
      src = name = iface = provider = '';
      adding = false;
      await load();
    } catch (e) {
      toasts.push('error', errorMessage(e));
    } finally {
      importing = false;
    }
  }

  async function openConnect(id: number) {
    try {
      preview = await api.previewConnect(id);
      connectOpen = true;
    } catch (e) {
      toasts.push('error', errorMessage(e));
    }
  }

  async function doConnect() {
    if (!preview) return;
    const id = preview.profile_id;
    busy = true;
    try {
      const r = await api.connectVpn(id);
      logs[id] = r.log;
      verifications[id] = r.verification;
      connectOpen = false;
      toasts.push(r.verification.routed_through_vpn ? 'success' : 'warning', r.verification.routed_through_vpn ? 'Connected. Internet traffic now goes through the tunnel.' : 'The interface is up but internet traffic is not routed through it.');
      await Promise.all([load(), app.refreshStatus(), app.refreshPublicIp(true)]);
    } catch (e) {
      toasts.push('error', errorMessage(e));
    } finally {
      busy = false;
    }
  }

  async function doDisconnect() {
    if (disconnectId === null) return;
    busy = true;
    try {
      await api.disconnectVpn(disconnectId);
      delete verifications[disconnectId];
      disconnectOpen = false;
      toasts.push('success', 'Disconnected. Routes and DNS were restored by wg-quick.');
      await Promise.all([load(), app.refreshStatus()]);
      void app.refreshPublicIp(true);
    } catch (e) {
      toasts.push('error', errorMessage(e));
    } finally {
      busy = false;
    }
  }

  const act = async (fn: () => Promise<void>) => {
    try {
      await fn();
    } catch (e) {
      toasts.push('error', errorMessage(e));
    }
  };

  async function doDelete() {
    if (deleteId === null) return;
    busy = true;
    await act(async () => {
      await api.deleteVpn(deleteId!, deleteFile);
      deleteOpen = false;
      await load();
    });
    busy = false;
  }

  async function saveEdit() {
    busy = true;
    await act(async () => {
      await api.updateVpn(edit.id, { name: edit.name, provider: edit.provider || null, expected_country: edit.expected_country || null, notes: edit.notes || null });
      editOpen = false;
      await load();
    });
    busy = false;
  }

  const unmanaged = $derived((app.status?.wireguard ?? []).filter((w) => w.profile_id === null));
</script>

<div class="page">
  <PageHeader title="VPN profiles" description="WireGuard profiles from your own VPN provider. Keys stay in a private file and are never shown, logged or stored in the database.">
    {#snippet actions()}{#if app.vpnProfiles.length}<button class="primary" onclick={() => (adding = !adding)}>{adding ? 'Cancel' : 'Import profile'}</button>{/if}{/snippet}
  </PageHeader>

  {#if app.info?.helper.problem}<p class="callout warn">Connecting is unavailable right now: {app.info.helper.problem}</p>{/if}

  {#if adding || (!loading && app.vpnProfiles.length === 0)}
    <Section label="Import a WireGuard configuration" boxed description="The file is checked and copied privately. Nothing connects until you press Connect.">
      <form class="imp" onsubmit={(e) => { e.preventDefault(); void doImport(); }}>
        <div class="file">
          <button type="button" onclick={pick}>{src ? 'Change file' : 'Choose .conf file'}</button>
          <span class="mono small {src ? '' : 'muted'}">{src || 'No file selected'}</span>
        </div>
        <div class="grid g4">
          <label class="field"><span>Name</span><input bind:value={name} maxlength="64" required /></label>
          <label class="field"><span>Interface</span><input bind:value={iface} maxlength="15" pattern="[A-Za-z0-9_=+.\-]+" required class="mono" /><span class="hint">≤ 15 characters</span></label>
          <label class="field"><span>Expected exit country</span><input bind:value={country} maxlength="2" placeholder="RU" /></label>
          <label class="field"><span>Provider</span><input bind:value={provider} maxlength="64" placeholder="optional" /></label>
        </div>
        <div class="spread">
          <p class="muted small">Files with PreUp/PostUp/PreDown/PostDown are refused (they would run commands as root). DNS= needs resolvconf.</p>
          <button class="primary" type="submit" disabled={importing || !src || !name || !iface}>{importing ? 'Importing…' : 'Import'}</button>
        </div>
      </form>
    </Section>
  {/if}

  <AsyncState {loading} {error}>
    {#if app.vpnProfiles.length}
      <div class="list">
        {#each app.vpnProfiles as v (v.profile.id)}
          {@const ver = verifications[v.profile.id]}
          {@const ps = peers[v.profile.id]}
          <VPNProfileCard view={v}>
            {#if ver}
              <div class="verify">
                <StatusBadge level={ver.interface_up ? 'good' : 'critical'} label={ver.interface_up ? 'Interface up' : 'Interface down'} />
                <StatusBadge level={ver.routed_through_vpn ? 'good' : 'critical'} label={ver.routed_through_vpn ? 'Traffic in tunnel' : `Traffic via ${ver.internet_interface ?? '?'}`} />
                {#if ver.public_ip}
                  <StatusBadge level={ver.exit_country_matches_expected === false ? 'critical' : ver.exit_country_matches_expected ? 'good' : 'unknown'} label="Exit {ver.public_ip.info.country_code ?? '?'} · {ver.public_ip.info.ip}" />
                {:else}<StatusBadge level="warning" label="Exit unknown" />{/if}
                {#if ver.connectivity}<span class="dim small">1.1.1.1 {ms(ver.connectivity.avg_ms)} · loss {pct(ver.connectivity.packet_loss_pct)}</span>{/if}
              </div>
            {/if}
            {#if ps}
              <table><thead><tr><th>Peer</th><th>Endpoint</th><th>Handshake</th><th class="r">Received / sent</th></tr></thead>
                <tbody>{#each ps.peers as p}<tr><td class="mono small">{p.public_key.slice(0, 10)}…</td><td class="mono small">{p.endpoint ?? '—'}</td><td>{p.latest_handshake ? relative(new Date(p.latest_handshake * 1000).toISOString()) : 'never'}</td><td class="r">{bytes(p.rx_bytes)} / {bytes(p.tx_bytes)}</td></tr>{/each}</tbody>
              </table>
            {/if}
            {#if logs[v.profile.id]}<details><summary>wg-quick output</summary><pre class="code">{logs[v.profile.id]}</pre></details>{/if}
            {#snippet actions()}
              {#if v.runtime.interface_exists}
                <button class="danger" onclick={() => { disconnectId = v.profile.id; disconnectOpen = true; }}>Disconnect</button>
                <button onclick={() => act(async () => { verifications[v.profile.id] = await api.verifyVpn(v.profile.id); })}>Verify exit</button>
                <button onclick={() => act(async () => { peers[v.profile.id] = await api.vpnPeerStatus(v.profile.id); })} title="Requires authentication">Peer status</button>
              {:else}
                <button class="primary" onclick={() => openConnect(v.profile.id)}>Connect…</button>
              {/if}
              <span class="grow"></span>
              <button class="ghost" onclick={() => { edit = { id: v.profile.id, name: v.profile.name, provider: v.profile.provider ?? '', expected_country: v.profile.expected_country ?? '', notes: v.profile.notes ?? '' }; editOpen = true; }}>Edit</button>
              <button class="ghost" onclick={() => { deleteId = v.profile.id; deleteOpen = true; }} disabled={v.runtime.interface_exists}>Delete</button>
            {/snippet}
          </VPNProfileCard>
        {/each}
      </div>
    {/if}
  </AsyncState>

  {#if unmanaged.length}
    <Section label="Other WireGuard interfaces" description="Not managed by this app. Shown for reference; never modified.">
      <table><tbody>{#each unmanaged as w}<tr><td class="mono">{w.name}</td><td class="dim">{w.up ? 'up' : 'down'}</td><td class="mono small dim">{w.addresses.map((a) => `${a.address}/${a.prefix_len}`).join(', ')}</td></tr>{/each}</tbody></table>
    </Section>
  {/if}
</div>

<ConfirmationDialog bind:open={connectOpen} title="Connect {preview?.interface ?? ''}" confirmLabel="Authenticate & connect" busy={busy} disabled={(preview?.blockers.length ?? 0) > 0} onconfirm={doConnect}>
  {#if preview}
    <div class="changes">
      <div class="eyebrow">What changes</div>
      <div class="ch"><span>Default route</span><span class="mono">{app.status?.internet_interface ?? '?'} <span class="muted">→</span> {preview.changes_default_route ? preview.interface : 'unchanged'}</span></div>
      <div class="ch"><span>DNS</span><span class="mono">{preview.changes_dns ? preview.dns_servers.join(', ') : 'unchanged'}</span></div>
      <div class="ch"><span>Endpoint</span><span class="mono">{preview.endpoint ?? '—'}</span></div>
      <div class="ch"><span>Routed networks</span><span class="mono">{preview.allowed_ips.join(', ')}</span></div>
    </div>
    {#each preview.blockers as b}<p class="callout bad">{b}</p>{/each}
    {#each preview.warnings as w}<p class="callout warn">{w}</p>{/each}
    {#if preview.helper.development}<p class="callout warn">Development helper in use ({preview.helper.path}).</p>{/if}
    <p class="muted small">Runs <code>wg-quick up</code> as root; you will be asked for your password. Undo with Disconnect or <code>sudo wg-quick down /run/wraithcs2/{preview.interface}.conf</code>.</p>
  {/if}
</ConfirmationDialog>

<ConfirmationDialog bind:open={disconnectOpen} title="Disconnect?" confirmLabel="Authenticate & disconnect" danger {busy} onconfirm={doDisconnect}>
  <p>Runs <code>wg-quick down</code>. Routes and DNS it changed are restored.</p>
</ConfirmationDialog>

<ConfirmationDialog bind:open={deleteOpen} title="Delete profile?" confirmLabel="Delete" danger {busy} onconfirm={doDelete}>
  <p>Removes the profile from the app.</p>
  <label class="check"><input type="checkbox" bind:checked={deleteFile} /><span>Also delete the app's private copy of the configuration. Your original file is never touched.</span></label>
</ConfirmationDialog>

<ConfirmationDialog bind:open={editOpen} title="Edit profile" confirmLabel="Save" {busy} onconfirm={saveEdit}>
  <label class="field"><span>Name</span><input bind:value={edit.name} maxlength="64" /></label>
  <div class="grid g2">
    <label class="field"><span>Provider</span><input bind:value={edit.provider} maxlength="64" /></label>
    <label class="field"><span>Expected exit country</span><input bind:value={edit.expected_country} maxlength="2" /></label>
  </div>
  <label class="field"><span>Notes</span><textarea rows="3" bind:value={edit.notes}></textarea></label>
</ConfirmationDialog>

<style>
  .imp { display: flex; flex-direction: column; gap: var(--s4); }
  .file { display: flex; align-items: center; gap: 12px; }
  .list { display: flex; flex-direction: column; gap: var(--s4); }
  .verify { display: flex; flex-wrap: wrap; gap: 8px 18px; align-items: center; padding: 10px 0; border-top: 1px solid var(--line); }
  .grow { flex: 1; }
  .changes { display: flex; flex-direction: column; border: 1px solid var(--line); border-radius: var(--r); padding: 10px 12px 4px; background: var(--bg); }
  .ch { display: flex; justify-content: space-between; gap: 16px; padding: 7px 0; border-top: 1px solid var(--line); font-size: 12.5px; }
  .changes .eyebrow { margin-bottom: 8px; }
  .ch > span:first-child { color: var(--ink-3); }
  .ch > span:last-child { text-align: right; overflow-wrap: anywhere; }
</style>
