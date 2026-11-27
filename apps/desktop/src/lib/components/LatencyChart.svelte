<script lang="ts">
  // Single-series latency line chart (no legend: the title names the series).
  // Crosshair + tooltip on hover/focus, a table view for accessibility, gaps
  // where no reply arrived (never interpolated), one y-axis only.
  import { ms, pct, timeOnly, dateTime } from '$lib/utils/format';

  export interface LatencyPoint {
    at: string;
    avg: number | null;
    loss: number;
    jitter: number | null;
  }

  let { points, title, height = 200, emptyText = 'No measurements yet.' }: {
    points: LatencyPoint[]; title: string; height?: number; emptyText?: string;
  } = $props();

  let width = $state(600);
  let hover = $state<number | null>(null);
  let showTable = $state(false);

  const pad = { top: 12, right: 12, bottom: 24, left: 44 };
  const innerW = $derived(Math.max(10, width - pad.left - pad.right));
  const innerH = $derived(Math.max(10, height - pad.top - pad.bottom));

  function niceMax(v: number): number {
    if (v <= 0) return 10;
    const p = Math.pow(10, Math.floor(Math.log10(v)));
    for (const m of [1, 2, 2.5, 5, 10]) if (m * p >= v) return m * p;
    return 10 * p;
  }

  const yMax = $derived(niceMax(Math.max(0, ...points.map((p) => p.avg ?? 0)) * 1.1));
  const ticks = $derived([0, 0.25, 0.5, 0.75, 1].map((f) => f * yMax));
  const x = (i: number) => pad.left + (points.length <= 1 ? innerW / 2 : (i / (points.length - 1)) * innerW);
  const y = (v: number) => pad.top + innerH - (v / yMax) * innerH;

  // Path with gaps at missing values.
  const path = $derived.by(() => {
    let d = '';
    let pen = false;
    points.forEach((p, i) => {
      if (p.avg === null) {
        pen = false;
        return;
      }
      d += `${pen ? 'L' : 'M'}${x(i).toFixed(1)},${y(p.avg).toFixed(1)}`;
      pen = true;
    });
    return d;
  });

  function onMove(e: PointerEvent) {
    const el = e.currentTarget as HTMLElement;
    const rect = el.getBoundingClientRect();
    const px = e.clientX - rect.left;
    if (points.length === 0) return;
    const rel = (px - pad.left) / innerW;
    hover = Math.min(points.length - 1, Math.max(0, Math.round(rel * (points.length - 1))));
  }

  function onKey(e: KeyboardEvent) {
    if (points.length === 0) return;
    if (e.key === 'ArrowLeft') hover = Math.max(0, (hover ?? points.length) - 1);
    else if (e.key === 'ArrowRight') hover = Math.min(points.length - 1, (hover ?? -1) + 1);
    else return;
    e.preventDefault();
  }

  const hp = $derived(hover !== null ? points[hover] : undefined);
  const valueText = $derived.by(() => {
    const p = hp ?? points[points.length - 1];
    return p ? `${dateTime(p.at)}: ${p.avg === null ? 'no reply' : ms(p.avg, 1)}, loss ${pct(p.loss)}` : 'no data';
  });
  const tipLeft = $derived(hover !== null ? Math.min(width - 170, Math.max(0, x(hover) + 10)) : 0);
</script>

<div class="chart">
  <div class="spread head">
    <span class="title">{title}</span>
    <button class="ghost sm" onclick={() => (showTable = !showTable)} aria-pressed={showTable}>
      {showTable ? 'Chart view' : 'Table view'}
    </button>
  </div>

  {#if points.length === 0}
    <div class="empty" style="height:{height}px">{emptyText}</div>
  {:else if showTable}
    <div class="table-wrap" style="max-height:{height + 40}px">
      <table>
        <thead><tr><th>Time</th><th class="r">Avg</th><th class="r">Jitter</th><th class="r">Loss</th></tr></thead>
        <tbody>
          {#each [...points].reverse() as p}
            <tr><td class="dim">{dateTime(p.at)}</td><td class="r">{ms(p.avg, 1)}</td><td class="r">{ms(p.jitter, 1)}</td><td class="r">{pct(p.loss)}</td></tr>
          {/each}
        </tbody>
      </table>
    </div>
  {:else}
    <div
      class="plot"
      bind:clientWidth={width}
      role="slider"
      tabindex="0"
      aria-label="{title}. Arrow keys step through {points.length} samples."
      aria-valuemin={0}
      aria-valuemax={points.length - 1}
      aria-valuenow={hover ?? points.length - 1}
      aria-valuetext={valueText}
      onpointermove={onMove}
      onpointerleave={() => (hover = null)}
      onkeydown={onKey}
      onblur={() => (hover = null)}
    >
      <svg {width} {height} aria-hidden="true">
        {#each ticks as t}
          <line class="grid" x1={pad.left} x2={pad.left + innerW} y1={y(t)} y2={y(t)} />
          <text class="axis" x={pad.left - 6} y={y(t) + 4} text-anchor="end">{t.toFixed(0)}</text>
        {/each}
        <text class="axis" x={pad.left} y={height - 6}>{timeOnly(points[0]?.at ?? '')}</text>
        <text class="axis" x={pad.left + innerW} y={height - 6} text-anchor="end">{timeOnly(points[points.length - 1]?.at ?? '')}</text>
        <text class="axis" x={4} y={pad.top + 4}>ms</text>

        <path d={path} class="line" />
        {#each points as p, i}
          {#if p.avg === null}
            <!-- no reply: marked at the baseline, never interpolated -->
            <line class="noreply" x1={x(i)} x2={x(i)} y1={pad.top + innerH - 6} y2={pad.top + innerH} />
          {:else if points.length < 40 || (hover === i)}
            <circle cx={x(i)} cy={y(p.avg)} r={hover === i ? 4.5 : 2.5} class="dot" />
          {/if}
        {/each}
        {#if hover !== null}
          <line class="crosshair" x1={x(hover)} x2={x(hover)} y1={pad.top} y2={pad.top + innerH} />
        {/if}
      </svg>
      {#if hp}
        <div class="tip" style="left:{tipLeft}px">
          <div class="tip-value">{hp.avg === null ? 'No reply' : ms(hp.avg, 1)}</div>
          <div class="tip-row"><span class="key"></span>average RTT</div>
          <div class="tip-row muted">jitter {ms(hp.jitter, 1)} · loss {pct(hp.loss)}</div>
          <div class="tip-row muted">{dateTime(hp.at)}</div>
        </div>
      {/if}
    </div>
  {/if}
</div>

<style>
  .chart { display: flex; flex-direction: column; gap: 8px; }
  .title { font-size: 12.5px; color: var(--ink-2); }
  .plot { position: relative; width: 100%; border-radius: var(--r); }
  svg { display: block; }
  .plot:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
  .grid { stroke: var(--line); stroke-width: 1; }
  .axis { fill: var(--ink-3); font-size: 10.5px; font-family: var(--font-mono); }
  .line { fill: none; stroke: var(--accent); stroke-width: 2; stroke-linejoin: round; stroke-linecap: round; }
  .dot { fill: var(--accent); stroke: var(--bg); stroke-width: 2; }
  .noreply { stroke: var(--critical); stroke-width: 2; }
  .crosshair { stroke: var(--ink-3); stroke-width: 1; stroke-dasharray: 2 3; }
  .tip { position: absolute; top: 4px; pointer-events: none; background: var(--raise); border: 1px solid var(--line-strong); border-radius: var(--r); padding: 8px 10px; font-size: 12px; min-width: 160px; box-shadow: 0 10px 30px rgba(0,0,0,0.4); }
  .tip-value { font: 500 16px/1.2 var(--font-mono); color: var(--ink-1); }
  .tip-row { display: flex; align-items: center; gap: 6px; color: var(--ink-2); margin-top: 2px; }
  .tip-row.muted { color: var(--ink-3); }
  .key { display: inline-block; width: 12px; height: 2px; background: var(--accent); }
  .empty { display: flex; align-items: center; justify-content: center; color: var(--ink-3); border: 1px dashed var(--line-strong); border-radius: 8px; font-size: 12.5px; }
  .table-wrap { overflow: auto; }
</style>
