<script lang="ts">
  // Modal confirmation for privileged or destructive actions.
  import type { Snippet } from 'svelte';
  let { open = $bindable(false), title, confirmLabel = 'Confirm', danger = false, busy = false, disabled = false, onconfirm, children }: {
    open?: boolean; title: string; confirmLabel?: string; danger?: boolean; busy?: boolean; disabled?: boolean;
    onconfirm: () => void | Promise<void>; children: Snippet;
  } = $props();
  let dialog: HTMLDialogElement | undefined = $state();
  $effect(() => {
    if (!dialog) return;
    if (open && !dialog.open) dialog.showModal();
    if (!open && dialog.open) dialog.close();
  });
</script>

<dialog bind:this={dialog} onclose={() => (open = false)} aria-labelledby="dlg-title">
  <h2 id="dlg-title">{title}</h2>
  <div class="body">{@render children()}</div>
  <div class="actions">
    <button type="button" onclick={() => (open = false)} disabled={busy}>Cancel</button>
    <button type="button" class={danger ? 'danger' : 'primary'} onclick={onconfirm} disabled={busy || disabled}>
      {busy ? 'Working…' : confirmLabel}
    </button>
  </div>
</dialog>

<style>
  dialog {
    background: var(--surface-1);
    color: var(--text-1);
    border: 1px solid var(--border-strong);
    border-radius: 10px;
    padding: var(--space-5);
    width: min(760px, 92vw);
    max-height: 88vh;
  }
  dialog::backdrop { background: rgba(0, 0, 0, 0.6); }
  .body { margin: var(--space-4) 0; display: flex; flex-direction: column; gap: var(--space-3); overflow: auto; max-height: 62vh; }
  .actions { display: flex; justify-content: flex-end; gap: var(--space-2); }
</style>
