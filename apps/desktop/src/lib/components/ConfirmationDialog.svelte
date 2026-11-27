<script lang="ts">
  // Modal confirmation for privileged or destructive actions.
  import type { Snippet } from 'svelte';
  let { open = $bindable(false), title, confirmLabel = 'Confirm', danger = false, busy = false, disabled = false, onconfirm, children, wide = false }: {
    open?: boolean; title: string; confirmLabel?: string; danger?: boolean; busy?: boolean; disabled?: boolean;
    onconfirm: () => void | Promise<void>; children: Snippet; wide?: boolean;
  } = $props();
  let dialog: HTMLDialogElement | undefined = $state();
  $effect(() => {
    if (!dialog) return;
    if (open && !dialog.open) dialog.showModal();
    if (!open && dialog.open) dialog.close();
  });
</script>

<dialog bind:this={dialog} class:wide onclose={() => (open = false)} aria-labelledby="dlg-title">
  <header><h2 id="dlg-title">{title}</h2></header>
  <div class="body">{@render children()}</div>
  <footer>
    <button type="button" onclick={() => (open = false)} disabled={busy}>Cancel</button>
    <button type="button" class={danger ? 'danger' : 'primary'} onclick={onconfirm} disabled={busy || disabled}>{busy ? 'Working…' : confirmLabel}</button>
  </footer>
</dialog>

<style>
  dialog { background: var(--panel); color: var(--ink-1); border: 1px solid var(--line-strong); border-radius: 10px; padding: 0; width: min(560px, 92vw); max-height: 88vh; box-shadow: 0 24px 80px rgba(0, 0, 0, 0.55); }
  dialog.wide { width: min(780px, 94vw); }
  dialog::backdrop { background: rgba(5, 5, 4, 0.72); }
  header { padding: var(--s4) var(--s5); border-bottom: 1px solid var(--line); }
  .body { padding: var(--s4) var(--s5); display: flex; flex-direction: column; gap: var(--s3); overflow: auto; max-height: 64vh; font-size: 13px; }
  footer { display: flex; justify-content: flex-end; gap: var(--s2); padding: var(--s3) var(--s5); border-top: 1px solid var(--line); background: var(--bg); border-radius: 0 0 10px 10px; }
</style>
