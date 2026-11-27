<script lang="ts">
  import { onMount } from 'svelte';
  import { page } from '$app/state';
  import { api, errorMessage } from '$lib/services/api';
  import { app } from '$lib/stores/app.svelte';
  import { toasts } from '$lib/stores/toasts.svelte';
  import type { FirewallChange, FirewallInspectView, FirewallPreview, PopView } from '$lib/types/api';
  import PageHeader from '$lib/components/PageHeader.svelte';
  import Section from '$lib/components/Section.svelte';
  import AsyncState from '$lib/components/AsyncState.svelte';
  import StatusBadge from '$lib/components/StatusBadge.svelte';
  import ConfirmationDialog from '$lib/components/ConfirmationDialog.svelte';
  import FirewallRuleList from '$lib/components/FirewallRuleList.svelte';
  import PopPicker from '$lib/components/PopPicker.svelte';
  import CommandLine from '$lib/components/CommandLine.svelte';
  import { dateTime, relative } from '$lib/utils/format';

  let pops = $state<PopView[]>([]);
  let observe = $state<string[]>([]);
  let block = $state<string[]>([]);
  let preview = $state<FirewallPreview | null>(null);
  let previewKey = $state('');
  const keyOf = (o: string[], b: string[]) => JSON.stringify([[...o].sort(), [...b].sort()]);
  const stale = $derived(preview !== null && keyOf(observe, block) !== previewKey);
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

  const loadHistory = async () => (history = await api.firewallHistory().catch(() => []));

  onMount(async () => {
    pops = (await api.regions().catch(() => null))?.pops.filter((p) => p.relays.length > 0) ?? [];
    const q = page.url.searchParams.get('block');
    if (q) block = q.split(',').filter((c) => pops.some((p) => p.code === c));
    await loadHistory();
  });

  async function doPreview() {
    previewing = true;
    previewError = null;
    try {
      const key = keyOf(observe, block);
      preview = await api.firewallPreview({ observe_pops: observe, block_pops: block });
      previewKey = key;
    } catch (e) {
      preview = null;
      previewError = errorMessage(e);
    } finally {
      previewing = false;
    }
  }

  async function run(fn: () => Promise<{ message: string }>, close: () => void) {
    busy = true;
    try {
      toasts.push('success', (await fn()).message);
      close();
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

  const dryRun = $derived(app.settings?.firewall_dry_run ?? true);
  const lastApplied = $derived(history.find((h) => h.status === 'applied') ?? null);
</script>

<div class="page">
  <PageHeader title="Firewall" description="All rules live in one table, inet wraithcs2. The app never flushes your ruleset or touches other tables. Only outbound UDP to Valve relay addresses can be dropped, so LAN, SSH, DNS and ping keep working.">
    {#snippet meta()}
      <StatusBadge level={dryRun ? 'info' : 'warning'} label={dryRun ? 'Dry-run mode: changes are validated and recorded, not applied' : 'Live mode: approved changes are applied'} />
    {/snippet}
  </PageHeader>

  <div class="work">
    <Section label="1 · Choose relays" description="Observe counts packets so you can see which POPs CS2 talks to. Block makes a POP unreachable for CS2; it never chooses one for you.">
      {#if pops.length}
        <PopPicker {pops} bind:observe bind:block />
      {:else}
        <AsyncState empty emptyText="Valve relay data is not loaded yet. Download it on Server regions." />
      {/if}
      <div class="row go">
        <button class="primary" onclick={doPreview} disabled={previewing || (!observe.length && !block.length)}>{previewing ? 'Validating…' : 'Preview & validate'}</button>
        <span class="muted small">Validation runs without root, in a throw-away network namespace.</span>
      </div>
    </Section>

    <aside class="pv">
      <Section label="2 · Review">
        <AsyncState loading={previewing} error={previewError} empty={!preview} emptyText="Pick relays and preview. You will see the exact rules before anything changes.">
          {#if preview}
            <div class="stack">
              {#if stale}<p class="callout warn">Selection changed since this preview. Preview again before applying.</p>{/if}
              <div class="row">
                <StatusBadge level={preview.syntax_check.ok ? 'good' : preview.syntax_check.performed ? 'critical' : 'warning'} label={preview.syntax_check.ok ? 'nft accepted the rules' : preview.syntax_check.performed ? 'nft rejected the rules' : 'Not validated locally'} />
                <span class="dim small">{preview.observe_count} observed · {preview.block_count} blocked</span>
              </div>
              {#if preview.syntax_check.message}<p class="callout">{preview.syntax_check.message}</p>{/if}
              {#each preview.warnings as w}<p class="callout warn">{w}</p>{/each}
              <pre class="code" aria-label="nftables rules">{preview.script}</pre>
              <p class="muted small">Never blockable here: <span class="mono">{preview.protected.join(', ') || 'none detected'}</span></p>
              <button class="primary" onclick={() => (applyOpen = true)} disabled={stale || (preview.syntax_check.performed && !preview.syntax_check.ok)}>{preview.dry_run ? 'Record dry run…' : 'Apply…'}</button>
            </div>
          {/if}
        </AsyncState>
      </Section>
    </aside>
  </div>

  <Section label="Current state" description="Reading nftables needs root, so you will be asked to authenticate. Nothing is changed.">
    {#snippet actions()}
      <button onclick={doInspect} disabled={inspecting}>{inspecting ? 'Reading…' : 'Inspect'}</button>
      <button onclick={() => (rollbackOpen = true)} disabled={!lastApplied}>Roll back</button>
      <button class="danger" onclick={() => (removeOpen = true)}>Remove table</button>
    {/snippet}
    <AsyncState loading={inspecting} error={inspectError} empty={!inspect} emptyText="Not inspected yet.">
      {#if inspect}<FirewallRuleList view={inspect} />{/if}
    </AsyncState>
  </Section>

  <Section label="History">
    {#if history.length === 0}
      <p class="dim">No changes recorded. This app has never modified your firewall.</p>
    {:else}
      <table>
        <thead><tr><th>When</th><th>Action</th><th>Status</th><th>Details</th></tr></thead>
        <tbody>
          {#each history as h}
            <tr>
              <td class="dim nowrap" title={dateTime(h.created_at)}>{relative(h.created_at)}</td>
              <td style="text-transform:capitalize">{h.action}</td>
              <td><StatusBadge level={h.status === 'applied' ? 'good' : h.status === 'failed' ? 'critical' : 'info'} label={h.status === 'dry_run' ? 'Dry run' : h.status} quiet /></td>
              <td class="small dim">{h.message ?? ''} <details><summary>rules</summary><pre class="code">{h.script}</pre></details></td>
            </tr>
          {/each}
        </tbody>
      </table>
    {/if}
  </Section>

  <Section label="Emergency recovery" description="Removes every rule this app ever created, and nothing else.">
    <div class="grid g2"><CommandLine cmd="sudo nft delete table inet wraithcs2" /></div>
  </Section>
</div>

<ConfirmationDialog bind:open={applyOpen} wide title={dryRun ? 'Record a dry run' : 'Apply firewall rules'} confirmLabel={dryRun ? 'Record dry run' : 'Authenticate & apply'} danger={!dryRun} {busy} disabled={!reviewed}
  onconfirm={() => run(() => api.firewallApply({ observe_pops: preview!.observe_pops, block_pops: preview!.block_pops }, preview!.script_sha256), () => { applyOpen = false; reviewed = false; })}>
  {#if preview}
    <p>{dryRun ? 'Dry-run mode is on: nothing changes. The validated rules are added to the history. Turn dry-run off in Settings to apply for real.' : 'Atomically replaces table inet wraithcs2 with these rules. Other tables are not touched; the previous state is saved for rollback.'}</p>
    <pre class="code">{preview.script}</pre>
    <label class="check"><input type="checkbox" bind:checked={reviewed} /><span>I reviewed these rules</span></label>
  {/if}
</ConfirmationDialog>

<ConfirmationDialog bind:open={removeOpen} title="Remove the app table?" confirmLabel="Authenticate & remove" danger {busy} onconfirm={() => run(api.firewallRemove, () => (removeOpen = false))}>
  <p>Deletes <code>table inet wraithcs2</code>. Nothing else in your firewall is affected.</p>
</ConfirmationDialog>

<ConfirmationDialog bind:open={rollbackOpen} title="Roll back?" confirmLabel="Authenticate & roll back" danger {busy} onconfirm={() => run(api.firewallRollback, () => (rollbackOpen = false))}>
  <p>Restores the table as it was before the change {relative(lastApplied?.created_at)}{lastApplied?.previous_plan_json ? '' : ' (it did not exist then, so it will be removed)'}.</p>
</ConfirmationDialog>

<style>
  .work { display: grid; grid-template-columns: minmax(0, 1.25fr) minmax(0, 1fr); gap: var(--s6); align-items: start; }
  .pv { position: sticky; top: 88px; }
  .go { margin-top: var(--s4); }
  @media (max-width: 1180px) { .work { grid-template-columns: 1fr; } .pv { position: static; } }
</style>
