<script lang="ts">
  import Icon from './Icon.svelte';
  let { text, label = 'Copy' }: { text: string; label?: string } = $props();
  let done = $state(false);
  async function copy() {
    try {
      await navigator.clipboard.writeText(text);
    } catch {
      const ta = document.createElement('textarea');
      ta.value = text;
      document.body.appendChild(ta);
      ta.select();
      document.execCommand('copy');
      ta.remove();
    }
    done = true;
    setTimeout(() => (done = false), 1400);
  }
</script>

<button class="ghost sm" onclick={copy} aria-label="{label}: {text}"><Icon name={done ? 'check' : 'copy'} size={13} />{done ? 'Copied' : label}</button>
