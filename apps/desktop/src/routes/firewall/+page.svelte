<script lang="ts">
  import { onMount } from 'svelte';
  import { page } from '$app/state';
  import { api, errorMessage } from '$lib/services/api';
  import { app } from '$lib/stores/app.svelte';
  import { toasts } from '$lib/stores/toasts.svelte';
  import type { FirewallChange, FirewallInspectView, FirewallPreview, PopView } from '$lib/types/api';
  import Panel from '$lib/components/Panel.svelte';
  import AsyncState from '$lib/components/AsyncState.svelte';
  import StatusBadge from '$lib/components/StatusBadge.svelte';
  import ConfirmationDialog from '$lib/components/ConfirmationDialog.svelte';
  import FirewallRuleList from '$lib/components/FirewallRuleList.svelte';
  import { dateTime } from '$lib/utils/format';

  let pops = $state<PopView[]>([]);
  let observe = $state<string[]>([]);
  let block = $state<string[]>([]);
  let preview = $state<FirewallPreview | null>(null);
  let previewing = $state(false);
  let previewError = $state<string | null>(null);
  let inspect = $state<FirewallInspectView | null>(null);
  let inspecting = $state(false);
  let inspectError = $state<string | null>(null);
  let history = $state<FirewallChange[]>([]);
  let applyOpen = $state(false);
  let reviewed = $state(false);
  let busy = $state(false);
  let removeOpen = $state(false);
  let rollbackOpen = $state(false);

  async function loadHistory() {
    history = await api.firewallHistory().catch(() => []);
  }

  onMount(async () => {
    try {
      pops = (await api.regions()).pops.filter((p) => p.relays.length > 0);
    } catch (e) {
      previewError = errorMessage(e);
    }
    const q = page.url.searchParams.get('block');
    if (q) block = q.split(',').filter((c) => pops.some((p) => p.code === c));
    await loadHistory();
  });

  async function doPreview() {
    previewing = true;
    previewError = null;
    try {
      preview = await api.firewallPreview({ observe_pops: observe, block_pops: block });
    } catch (e) {
      preview = null;
      previewError = errorMessage(e);
    } finally {
      previewing = false;
    }
  }

  async function doApply() {
    if (!preview) return;
    busy = true;
    try {
      const r = await api.firewallApply({ observe_pops: preview.observe_pops, block_pops: preview.block_pops }, preview.script_sha256);
      toasts.push(r.dry_run ? 'info' : 'success', r.message);
      applyOpen = false;
      reviewed = false;
      await loadHistory();
    } catch (e) {
      toasts.push('error', errorMessage(e));
    } finally {
      busy = false;
    }
  }

  async function doInspect() {
    inspecting = true;
    inspectError = null;
    try {
      inspect = await api.firewallInspect();
    } catch (e) {
      inspectError = errorMessage(e);
    } finally {
      inspecting = false;
    }
  }

  async function doRemove() {
    busy = true;
    try {
      toasts.push('success', (await api.firewallRemove()).message);
      removeOpen = false;
      await loadHistory();
    } catch (e) {
      toasts.push('error', errorMessage(e));
    } finally {
      busy = false;
    }
  }

  async function doRollback() {
    busy = true;
    try {
      toasts.push('success', `Rolled back. ${(await api.firewallRollback()).message}`);
      rollbackOpen = false;
      await loadHistory();
    } catch (e) {
      toasts.push('error', errorMessage(e));
    } finally {
      busy = false;
    }
  }

  const dryRun = $derived(app.settings?.firewall_dry_run ?? true);
  const lastApplied = $derived(history.find((h) => h.status === 'applied') ?? null);
</script>

<div class="page">
  <div class="page-header">
    <div>
      <h1>Firewall</h1>
      <p>
        All rules live in one table, <span class="mono">inet wraithcs2</span>. The app never flushes the ruleset or touches other tables. Only
        outbound UDP to listed Valve relay addresses can be dropped, so LAN, SSH, DNS and ICMP diagnostics keep working.
      </p>
    </div>
    <StatusBadge level={dryRun ? 'info' : 'warning'} label={dryRun ? 'Dry-run mode (Settings)' : 'Live mode: changes will be applied'} />
  </div>

  <div class="grid cols-2">
    <Panel title="1 · Choose relays">
      <div class="grid cols-2">
        <label>Observe (count packets, never block)
          <select multiple size="10" bind:value={observe}>
            {#each pops as p}<option value={p.code}>{p.code} — {p.description}</option>{/each}
          </select>
        </label>
        <label>Block outbound UDP (region filter)
          <select multiple size="10" bind:value={block}>
            {#each pops as p}<option value={p.code}>{p.code} — {p.description}</option>{/each}
          </select>
        </label>
      </div>
      <div class="row" style="margin-top:10px">
        <button onclick={() => (observe = pops.map((p) => p.code))}>Observe all POPs</button>
        <button class="ghost" onclick={() => { observe = []; block = []; }}>Clear</button>
        <button class="primary" onclick={doPreview} disabled={previewing}>{previewing ? 'Validating…' : 'Preview & validate'}</button>
      </div>
      <p class="muted small" style="margin-top:8px">Relay addresses come only from Valve's SDR config. Blocking a POP makes CS2 treat it as unreachable; it does not choose a region and guarantees nothing about matchmaking.</p>
    </Panel>

    <Panel title="2 · Preview">
      <AsyncState loading={previewing} error={previewError} empty={!preview} emptyText="Choose relays and press Preview. Validation runs without root, in a throw-away network namespace.">
        {#if preview}
          <div class="row">
            <StatusBadge level={preview.syntax_check.ok ? 'good' : preview.syntax_check.performed ? 'critical' : 'warning'}
              label={preview.syntax_check.ok ? 'nft syntax OK' : preview.syntax_check.performed ? 'nft rejected the ruleset' : 'Syntax check unavailable'} />
            <span class="secondary small">{preview.observe_count} observed · {preview.block_count} blocked · {preview.syntax_check.method}</span>
          </div>
          {#if preview.syntax_check.message}<p class="note">{preview.syntax_check.message}</p>{/if}
          {#each preview.warnings as w}<p class="note">{w}</p>{/each}
          <p class="muted small">Protected (never blockable): <span class="mono">{preview.protected.join(', ') || 'none detected'}</span></p>
          <pre class="script" aria-label="nftables script">{preview.script}</pre>
          <div class="row" style="margin-top:10px">
            <button class="primary" onclick={() => (applyOpen = true)} disabled={preview.syntax_check.performed && !preview.syntax_check.ok}>
              {preview.dry_run ? 'Record dry run…' : 'Apply…'}
            </button>
            <span class="muted small mono">sha256 {preview.script_sha256.slice(0, 16)}…</span>
          </div>
        {/if}
      </AsyncState>
    </Panel>
  </div>

  <Panel title="Current state" subtitle="Reading nftables requires root; you will be asked to authenticate. Nothing is changed.">
    {#snippet actions()}
      <button onclick={doInspect} disabled={inspecting}>{inspecting ? 'Reading…' : 'Inspect firewall'}</button>
      <button onclick={() => (rollbackOpen = true)} disabled={!lastApplied}>Roll back last change…</button>
      <button class="danger" onclick={() => (removeOpen = true)}>Remove app table…</button>
    {/snippet}
    <AsyncState loading={inspecting} error={inspectError} empty={!inspect} emptyText="Not inspected yet.">
      {#if inspect}<FirewallRuleList view={inspect} /><p class="muted small">Inspected {dateTime(inspect.inspected_at)}</p>{/if}
    </AsyncState>
  </Panel>

  <Panel title="Change history">
    {#if history.length === 0}
      <p class="muted">No changes recorded. The application has never modified the firewall.</p>
    {:else}
      <table>
        <thead><tr><th>When</th><th>Action</th><th>Status</th><th>Details</th></tr></thead>
        <tbody>
          {#each history as h}
            <tr>
              <td>{dateTime(h.created_at)}</td><td>{h.action}</td>
              <td><StatusBadge level={h.status === 'applied' ? 'good' : h.status === 'failed' ? 'critical' : 'info'} label={h.status.replace('_', ' ')} /></td>
              <td class="small">{h.message ?? ''}<details><summary>script</summary><pre class="script">{h.script}</pre></details></td>
            </tr>
          {/each}
        </tbody>
      </table>
    {/if}
  </Panel>

  <Panel title="Emergency recovery">
    <p>If anything looks wrong, this command removes every rule the application ever created and nothing else:</p>
    <pre class="script">sudo nft delete table inet wraithcs2</pre>
    <p class="muted small">Or run <span class="mono">scripts/emergency-restore.sh</span> from the project directory. It also stops any WireGuard interface the app started.</p>
  </Panel>
</div>

<ConfirmationDialog bind:open={applyOpen} title={dryRun ? 'Record a dry run' : 'Apply firewall changes'} confirmLabel={dryRun ? 'Record dry run' : 'Authenticate & apply'} danger={!dryRun} busy={busy} disabled={!reviewed} onconfirm={doApply}>
  {#if preview}
    {#if dryRun}
      <p>Dry-run mode is on, so nothing will change. The validated ruleset is recorded in the history. Turn off dry-run in Settings to apply for real.</p>
    {:else}
      <p>This atomically replaces <span class="mono">table inet wraithcs2</span> with the ruleset below. Other tables are not touched. The previous state is saved for rollback.</p>
    {/if}
    <pre class="script">{preview.script}</pre>
    <label class="inline"><input type="checkbox" bind:checked={reviewed} /> I reviewed the rules above</label>
  {/if}
</ConfirmationDialog>

<ConfirmationDialog bind:open={removeOpen} title="Remove the application table?" confirmLabel="Authenticate & remove" danger {busy} onconfirm={doRemove}>
  <p>Runs <span class="mono">delete table inet wraithcs2</span>. No other firewall configuration is affected.</p>
</ConfirmationDialog>

<ConfirmationDialog bind:open={rollbackOpen} title="Roll back?" confirmLabel="Authenticate & roll back" danger {busy} onconfirm={doRollback}>
  <p>Restores the application table to its state before the change at {dateTime(lastApplied?.created_at)}{lastApplied?.previous_plan_json ? '' : ' (it did not exist then, so it is removed)'}.</p>
</ConfirmationDialog>
