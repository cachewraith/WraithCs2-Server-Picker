<script lang="ts">
  import { onMount } from 'svelte';
  import { open as openDialog } from '@tauri-apps/plugin-dialog';
  import { api, errorMessage } from '$lib/services/api';
  import { app } from '$lib/stores/app.svelte';
  import { toasts } from '$lib/stores/toasts.svelte';
  import type { ConnectPreview, ConnectResult, VpnProfileView, VpnVerification, WgStatus } from '$lib/types/api';
  import Panel from '$lib/components/Panel.svelte';
  import AsyncState from '$lib/components/AsyncState.svelte';
  import VPNProfileCard from '$lib/components/VPNProfileCard.svelte';
  import ConfirmationDialog from '$lib/components/ConfirmationDialog.svelte';
  import StatusBadge from '$lib/components/StatusBadge.svelte';
  import { bytes, ms, pct, relative } from '$lib/utils/format';

  let views = $state<VpnProfileView[]>([]);
  let loading = $state(true);
  let error = $state<string | null>(null);

  // import form
  let src = $state('');
  let name = $state('');
  let iface = $state('');
  let provider = $state('');
  let country = $state('RU');
  let notes = $state('');
  let importing = $state(false);

  // dialogs
  let connectOpen = $state(false);
  let preview = $state<ConnectPreview | null>(null);
  let actionBusy = $state(false);
  let lastResult = $state<{ id: number; result: ConnectResult } | null>(null);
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
    loading = true;
    try {
      views = await api.vpnProfiles();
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
    if (typeof f === 'string') {
      src = f;
      const stem = (f.split('/').pop() ?? '').replace(/\.conf$/, '');
      const clean = stem.replace(/[^A-Za-z0-9_=+.-]/g, '').replace(/^-+/, '').slice(0, 15);
      if (!iface) iface = clean ? `wr-${clean}`.slice(0, 15) : 'wraith-vpn';
      if (!name) name = stem || 'WireGuard profile';
    }
  }

  async function doImport() {
    importing = true;
    try {
      await api.importVpn({ source_path: src, name, interface_name: iface, provider: provider || null, expected_country: country || null, notes: notes || null });
      toasts.push('success', `Imported "${name}". The original file was not modified; a private copy (mode 0600) is stored in the app data directory.`);
      src = name = iface = provider = notes = '';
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
    actionBusy = true;
    try {
      const result = await api.connectVpn(preview.profile_id);
      lastResult = { id: preview.profile_id, result };
      verifications[preview.profile_id] = result.verification;
      connectOpen = false;
      toasts.push(result.verification.routed_through_vpn ? 'success' : 'warning', result.verification.routed_through_vpn ? 'Connected. Internet traffic now goes through the tunnel.' : 'Interface is up, but internet traffic is not routed through it.');
      await Promise.all([load(), app.refreshStatus(), app.refreshPublicIp(true)]);
    } catch (e) {
      toasts.push('error', errorMessage(e));
    } finally {
      actionBusy = false;
    }
  }

  async function doDisconnect() {
    if (disconnectId === null) return;
    actionBusy = true;
    try {
      await api.disconnectVpn(disconnectId);
      disconnectOpen = false;
      toasts.push('success', 'Disconnected. wg-quick restored the previous routes and DNS.');
      await Promise.all([load(), app.refreshStatus()]);
      void app.refreshPublicIp(true);
    } catch (e) {
      toasts.push('error', errorMessage(e));
    } finally {
      actionBusy = false;
    }
  }

  async function verify(id: number) {
    try {
      verifications[id] = await api.verifyVpn(id);
    } catch (e) {
      toasts.push('error', errorMessage(e));
    }
  }

  async function peerStatus(id: number) {
    try {
      peers[id] = await api.vpnPeerStatus(id);
    } catch (e) {
      toasts.push('error', errorMessage(e));
    }
  }

  async function doDelete() {
    if (deleteId === null) return;
    actionBusy = true;
    try {
      await api.deleteVpn(deleteId, deleteFile);
      deleteOpen = false;
      await load();
    } catch (e) {
      toasts.push('error', errorMessage(e));
    } finally {
      actionBusy = false;
    }
  }

  function startEdit(v: VpnProfileView) {
    edit = { id: v.profile.id, name: v.profile.name, provider: v.profile.provider ?? '', expected_country: v.profile.expected_country ?? '', notes: v.profile.notes ?? '' };
    editOpen = true;
  }

  async function saveEdit() {
    actionBusy = true;
    try {
      await api.updateVpn(edit.id, { name: edit.name, provider: edit.provider || null, expected_country: edit.expected_country || null, notes: edit.notes || null });
      editOpen = false;
      await load();
    } catch (e) {
      toasts.push('error', errorMessage(e));
    } finally {
      actionBusy = false;
    }
  }

  const unmanaged = $derived((app.status?.wireguard ?? []).filter((w) => w.profile_id === null));
</script>

<div class="page">
  <div class="page-header">
    <div>
      <h1>VPN Profiles</h1>
      <p>WireGuard profiles you import from your own VPN provider. Private keys stay in a 0600 file and are never shown, logged or stored in the database. Connecting always asks for confirmation and for your password through polkit.</p>
    </div>
  </div>

  {#if app.info?.helper.problem}<div class="note">Connecting is unavailable: {app.info.helper.problem}</div>{/if}

  <AsyncState {loading} {error} empty={views.length === 0} emptyText="No profiles yet. Import a .conf file from your VPN provider below.">
    <div class="grid cols-2">
      {#each views as v (v.profile.id)}
        <div class="stack">
          <VPNProfileCard view={v}>
            {#snippet actions()}
              {#if v.runtime.interface_exists}
                <button class="danger" onclick={() => { disconnectId = v.profile.id; disconnectOpen = true; }}>Disconnect…</button>
                <button onclick={() => verify(v.profile.id)}>Verify exit</button>
                <button onclick={() => peerStatus(v.profile.id)} title="Requires authentication">Peer status</button>
              {:else}
                <button class="primary" onclick={() => openConnect(v.profile.id)}>Connect…</button>
              {/if}
              <button class="ghost" onclick={() => startEdit(v)}>Edit</button>
              <button class="ghost" onclick={() => { deleteId = v.profile.id; deleteOpen = true; }} disabled={v.runtime.interface_exists}>Delete</button>
            {/snippet}
          </VPNProfileCard>
          {#if verifications[v.profile.id]}
            {@const ver = verifications[v.profile.id]!}
            <Panel title="Verification">
              <div class="row" style="flex-direction:column;align-items:flex-start;gap:6px">
                <StatusBadge level={ver.interface_up ? 'good' : 'critical'} label={ver.interface_up ? 'Interface up' : 'Interface not up'} />
                <StatusBadge level={ver.routed_through_vpn ? 'good' : 'critical'} label={ver.routed_through_vpn ? `Internet via ${ver.internet_interface}` : `Internet via ${ver.internet_interface ?? '?'} (not the tunnel)`} />
                {#if ver.public_ip}
                  <StatusBadge level={ver.exit_country_matches_expected === false ? 'critical' : ver.exit_country_matches_expected ? 'good' : 'unknown'}
                    label="Exit {ver.public_ip.info.ip} · {ver.public_ip.info.country_code ?? '?'} (estimate via {ver.public_ip.info.provider})" />
                {:else}<StatusBadge level="warning" label="Exit IP unknown: {ver.public_ip_error}" />{/if}
                {#if ver.connectivity}<span class="secondary small">1.1.1.1: {ms(ver.connectivity.avg_ms, 1)}, loss {pct(ver.connectivity.packet_loss_pct)}</span>{/if}
              </div>
              {#if lastResult?.id === v.profile.id && lastResult.result.log}
                <details style="margin-top:8px"><summary class="small">wg-quick output (redacted)</summary><pre class="script">{lastResult.result.log}</pre></details>
              {/if}
            </Panel>
          {/if}
          {#if peers[v.profile.id]}
            {@const ps = peers[v.profile.id]!}
            <Panel title="Peers on {ps.interface}">
              <table><thead><tr><th>Peer</th><th>Endpoint</th><th>Handshake</th><th class="num">rx / tx</th></tr></thead>
                <tbody>{#each ps.peers as p}<tr><td class="mono small">{p.public_key.slice(0, 12)}…</td><td class="mono small">{p.endpoint ?? '—'}</td><td>{p.latest_handshake ? relative(new Date(p.latest_handshake * 1000).toISOString()) : 'never'}</td><td class="num">{bytes(p.rx_bytes)} / {bytes(p.tx_bytes)}</td></tr>{/each}</tbody>
              </table>
            </Panel>
          {/if}
        </div>
      {/each}
    </div>
  </AsyncState>

  <Panel title="Import a WireGuard configuration" subtitle="The file is validated and copied; nothing is overwritten and nothing connects yet.">
    <form class="grid cols-3" onsubmit={(e) => { e.preventDefault(); void doImport(); }}>
      <label style="grid-column: span 3">Configuration file
        <div class="row"><input readonly value={src} placeholder="No file selected" style="flex:1" /><button type="button" onclick={pick}>Choose file…</button></div>
      </label>
      <label>Profile name<input bind:value={name} maxlength="64" required /></label>
      <label>Interface name (≤ 15 chars)<input bind:value={iface} maxlength="15" pattern="[A-Za-z0-9_=+.\-]+" required class="mono" /></label>
      <label>Expected exit country<input bind:value={country} maxlength="2" placeholder="RU" /></label>
      <label>Provider<input bind:value={provider} maxlength="64" /></label>
      <label style="grid-column: span 2">Notes<input bind:value={notes} maxlength="2000" /></label>
      <div><button class="primary" type="submit" disabled={importing || !src || !name || !iface}>{importing ? 'Importing…' : 'Import'}</button></div>
    </form>
    <p class="muted small" style="margin-top:10px">Configurations with PreUp/PostUp/PreDown/PostDown are refused because wg-quick would run those commands as root. Remove them from your copy first. If the file sets DNS=, the openresolv package must be installed.</p>
  </Panel>

  {#if unmanaged.length}
    <Panel title="Other WireGuard interfaces on this system" subtitle="Not managed by this application; shown read-only and never modified.">
      <table><tbody>{#each unmanaged as w}<tr><td class="mono">{w.name}</td><td>{w.up ? 'up' : 'down'}</td><td class="mono small">{w.addresses.map((a) => `${a.address}/${a.prefix_len}`).join(', ')}</td></tr>{/each}</tbody></table>
    </Panel>
  {/if}
</div>

<ConfirmationDialog bind:open={connectOpen} title="Connect {preview?.interface ?? ''}?" confirmLabel="Authenticate & connect" busy={actionBusy} disabled={(preview?.blockers.length ?? 0) > 0} onconfirm={doConnect}>
  {#if preview}
    <p>This runs <span class="mono">wg-quick up</span> as root through the privileged helper. You will be asked for your password.</p>
    <ul>
      <li>Endpoint: <span class="mono">{preview.endpoint ?? 'none'}</span></li>
      <li>Default route: <strong>{preview.changes_default_route ? 'will be replaced by the tunnel (full tunnel)' : 'unchanged (split tunnel)'}</strong></li>
      <li>DNS: <strong>{preview.changes_dns ? `will change to ${preview.dns_servers.join(', ')} via resolvconf` : 'unchanged'}</strong></li>
      <li>Routed networks: <span class="mono">{preview.allowed_ips.join(', ')}</span></li>
    </ul>
    {#each preview.blockers as b}<div class="note"><StatusBadge level="critical" label="Blocked" /> {b}</div>{/each}
    {#each preview.warnings as w}<div class="note"><StatusBadge level="warning" /> {w}</div>{/each}
    {#if preview.helper.development}<div class="note"><StatusBadge level="warning" label="Development helper" /> Using the user-owned helper from the build directory ({preview.helper.path}). Install it with scripts/install-helper.sh for normal use.</div>{/if}
    <p class="muted small">To undo: Disconnect here, or run <span class="mono">sudo wg-quick down /run/wraithcs2/{preview.interface}.conf</span>.</p>
  {/if}
</ConfirmationDialog>

<ConfirmationDialog bind:open={disconnectOpen} title="Disconnect?" confirmLabel="Authenticate & disconnect" danger busy={actionBusy} onconfirm={doDisconnect}>
  <p>Runs <span class="mono">wg-quick down</span> for this profile. Routes and DNS that wg-quick changed are restored.</p>
</ConfirmationDialog>

<ConfirmationDialog bind:open={deleteOpen} title="Delete profile?" confirmLabel="Delete" danger busy={actionBusy} onconfirm={doDelete}>
  <p>Removes the profile metadata.</p>
  <label class="inline"><input type="checkbox" bind:checked={deleteFile} /> Also delete the private copy of the configuration in the app data directory (your original file is never touched)</label>
</ConfirmationDialog>

<ConfirmationDialog bind:open={editOpen} title="Edit profile" confirmLabel="Save" busy={actionBusy} onconfirm={saveEdit}>
  <label>Name<input bind:value={edit.name} maxlength="64" /></label>
  <label>Provider<input bind:value={edit.provider} maxlength="64" /></label>
  <label>Expected exit country<input bind:value={edit.expected_country} maxlength="2" /></label>
  <label>Notes<textarea rows="3" bind:value={edit.notes}></textarea></label>
</ConfirmationDialog>

<style>
  .stack { display: flex; flex-direction: column; gap: var(--space-3); }
  ul { margin: 0; padding-left: 20px; display: flex; flex-direction: column; gap: 4px; }
</style>
