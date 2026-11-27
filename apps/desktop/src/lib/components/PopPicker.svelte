<script lang="ts">
  // Pick a mode per Valve POP (off / observe / block) in a searchable table.
  // Replaces multi-select boxes. `modes` lists which modes are offered.
  import type { PopView } from '$lib/types/api';
  type Mode = 'off' | 'observe' | 'block';
  let { pops, observe = $bindable([]), block = $bindable([]), modes = ['off', 'observe', 'block'], height = 340 }: {
    pops: PopView[]; observe?: string[]; block?: string[]; modes?: Mode[]; height?: number;
  } = $props();
  let q = $state('');

  const shown = $derived(
    pops.filter((p) => {
      const s = q.trim().toLowerCase();
      return !s || p.code.includes(s) || (p.description ?? '').toLowerCase().includes(s) || (p.country_name ?? '').toLowerCase().includes(s);
    })
  );
  const modeOf = (code: string): Mode => (block.includes(code) ? 'block' : observe.includes(code) ? 'observe' : 'off');
  function set(code: string, m: Mode) {
    observe = observe.filter((c) => c !== code);
    block = block.filter((c) => c !== code);
    if (m === 'observe') observe = [...observe, code];
    if (m === 'block') block = [...block, code];
  }
  function setAll(m: Mode) {
    const codes = shown.map((p) => p.code);
    observe = observe.filter((c) => !codes.includes(c));
    block = block.filter((c) => !codes.includes(c));
    if (m === 'observe') observe = [...observe, ...codes];
    if (m === 'block') block = [...block, ...codes];
  }
  const label: Record<Mode, string> = { off: 'Off', observe: 'Observe', block: 'Block' };
</script>

<div class="picker">
  <div class="spread bar">
    <input class="search" bind:value={q} placeholder="Filter POPs by code, city or country" aria-label="Filter POPs" />
    <div class="row">
      <span class="muted small">{observe.length ? `${observe.length} observed` : ''}{observe.length && block.length ? ' · ' : ''}{block.length ? `${block.length} blocked` : ''}</span>
      {#each modes as m}<button class="ghost sm" onclick={() => setAll(m)}>{m === 'off' ? 'Clear shown' : `${label[m]} shown`}</button>{/each}
    </div>
  </div>
  <div class="list" style="max-height:{height}px">
    <table>
      <tbody>
        {#each shown as p (p.code)}
          {@const m = modeOf(p.code)}
          <tr class="hover" class:on={m !== 'off'}>
            <td class="code mono">{p.code}</td>
            <td>{p.description ?? 'Unknown'}</td>
            <td class="muted small nowrap">{p.relays.length} relays</td>
            <td class="r">
              <div class="seg" role="radiogroup" aria-label="Mode for {p.code}">
                {#each modes as opt}
                  <button role="radio" aria-checked={m === opt} class:sel={m === opt} class={opt} onclick={() => set(p.code, opt)}>{label[opt]}</button>
                {/each}
              </div>
            </td>
          </tr>
        {/each}
      </tbody>
    </table>
  </div>
</div>

<style>
  .picker { display: flex; flex-direction: column; gap: 10px; }
  .search { max-width: 320px; }
  .list { overflow: auto; border: 1px solid var(--line); border-radius: var(--r); padding: 0 12px; }
  td { padding: 6px 12px; }
  .code { width: 64px; color: var(--ink-1); }
  tr.on td:first-child { box-shadow: inset 2px 0 0 var(--ink-1); padding-left: 8px; }
  .seg { display: inline-flex; border: 1px solid var(--line-strong); border-radius: var(--r); overflow: hidden; }
  .seg button { border: none; border-radius: 0; height: 24px; padding: 0 9px; font-size: 12px; color: var(--ink-3); }
  .seg button + button { border-left: 1px solid var(--line-strong); }
  .seg button.sel { background: var(--raise-2); color: var(--ink-1); }
  .seg button.block.sel { background: rgba(208, 59, 59, 0.16); color: #f2b0b0; }
</style>
