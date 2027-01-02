<!-- Lines, day by day, until today, which is not over and therefore dashed. The table form holds the same numbers. -->
<script lang="ts" module>
  export type Line = { name: string; color: string; /** Of the area under the first line. */ fill?: string; icon?: Platform; values: number[] };
  type SeriesGeometry = {
    line: Line;
    points: [number, number][];
    solid: string;
    dashed: string;
    area: string;
  };
  /** A smooth line that never goes above or below its points (monotone cubic). */
  function curve(points: [number, number][]): string[] {
    const n = points.length; if (n < 2) return [];
    const m = points.slice(1).map((p, i) => (p[1] - points[i][1]) / (p[0] - points[i][0]));
    const t = points.map((_, i) => i === 0 ? m[0] : i === n - 1 ? m[n - 2] : m[i - 1] * m[i] <= 0 ? 0 : 2 / (1 / m[i - 1] + 1 / m[i]));
    return points.slice(1).map((p, i) => { const d = (p[0] - points[i][0]) / 3; return `C${points[i][0] + d},${points[i][1] + t[i] * d} ${p[0] - d},${p[1] - t[i + 1] * d} ${p}`; });
  }
</script>

<script lang="ts">
  import type { Snippet } from 'svelte';
  import type { Platform } from '../lib/api';
  import { dayName, number } from '../lib/words';
  import Icon from './Icon.svelte';
  let { days, lines, label, help = '', show = number, least = 4, side }: { days: string[]; lines: Line[]; label: string; help?: string; show?: (n: number) => string; /** The top of the scale is never below this. */ least?: number; side?: Snippet } = $props();
  const H = 300, R = 14, T = 10, B = 28;
  let width = $state(0), at = $state<number>(), asTable = $state(false);
  // Two apps can have the same name, so a line is known by its name and colour.
  const id = (l: Line) => l.name + l.color;
  let hidden = $state<string[]>([]);
  let plotEl = $state<HTMLDivElement>();
  let plotLeft: number | null = null;

  const visibleLines = $derived.by(() => {
    if (!hidden.length || lines.length <= 1) return lines;
    const shown = lines.filter(l => !hidden.includes(id(l)));
    return shown.length ? shown : lines;
  });

  function toggleSeries(name: string) {
    if (lines.length <= 1) return;
    if (hidden.includes(name)) {
      hidden = hidden.filter(n => n !== name);
    } else if (visibleLines.length <= 1) {
      hidden = [];
    } else {
      hidden = [...hidden, name];
    }
  }

  // Round steps that give up to five lines.
  const most = $derived(Math.max(least, ...visibleLines.flatMap(l => l.values)));
  const step = $derived.by(() => { const e = 10 ** Math.floor(Math.log10(most / 4)); return [1, 2, 5, 10].map(k => k * e).find(s => s * 5 >= most)!; });
  const rows = $derived(Math.ceil(most / step)), L = $derived(18 + 7 * Math.max(...Array.from({ length: rows + 1 }, (_, k) => show(k * step).length)));
  const x = (i: number) => L + i * (width - L - R) / Math.max(1, days.length - 1);
  const y = (v: number) => T + (1 - v / (step * rows)) * (H - T - B);
  const every = $derived(Math.ceil(days.length / Math.max(2, Math.floor(Math.max(1, width - L - R) / (width < 440 ? 86 : 110)))));

  // Memoize cubic spline paths and x-axis ticks decoupled from pointer `at`.
  const xTicks = $derived.by(() => {
    if (!width) return [] as { i: number; x: number; label: string }[];
    const ticks: { i: number; x: number; label: string }[] = [];
    for (let i = 0; i < days.length; i++) {
      if (i % every === 0 && (i === 0 || x(i) < width - 38)) {
        ticks.push({ i, x: x(i), label: dayName(days[i]).slice(4) });
      }
    }
    return ticks;
  });

  const series = $derived.by<SeriesGeometry[]>(() => {
    if (!width || !days.length) return [];
    const primary = visibleLines[0];
    return visibleLines.toReversed().map(line => {
      const points = line.values.map((v, i): [number, number] => [x(i), y(v)]);
      const parts = curve(points);
      const solid = points.length ? `M${points[0]}${parts.slice(0, -1).join('')}` : '';
      const dashed = parts.length && points.length >= 2 ? `M${points.at(-2)}${parts.at(-1)}` : '';
      const area = line === primary && points.length
        ? `${solid}${parts.at(-1) ?? ''}L${x(days.length - 1)},${y(0)}L${x(0)},${y(0)}Z`
        : '';
      return { line, points, solid, dashed, area };
    });
  });

  $effect(() => {
    void width;
    plotLeft = null;
  });

  const clamp = (i: number) => Math.max(0, Math.min(days.length - 1, i));
  function cacheRect(el: HTMLElement) {
    plotLeft = el.getBoundingClientRect().left;
  }
  function point(e: PointerEvent & { currentTarget: HTMLElement }) {
    if (plotLeft === null) cacheRect(e.currentTarget);
    const span = Math.max(1, width - L - R);
    at = clamp(Math.round((e.clientX - plotLeft! - L) / span * (days.length - 1)));
  }
  function key(e: KeyboardEvent) {
    if (!days.length) return;
    if (e.key === 'ArrowLeft') { e.preventDefault(); at = clamp((at ?? days.length - 1) + (at === undefined ? 0 : -1)); }
    else if (e.key === 'ArrowRight') { e.preventDefault(); at = clamp((at ?? 0) + (at === undefined ? 0 : 1)); }
    else if (e.key === 'Home') { e.preventDefault(); at = 0; }
    else if (e.key === 'End') { e.preventDefault(); at = days.length - 1; }
    else if (e.key === 'Escape') { at = undefined; }
  }
</script>

<div class="chart">
  <div class="line">
    <div class="legend" role={lines.length > 1 ? 'group' : undefined} aria-label={lines.length > 1 ? 'Series visibility' : undefined}>
      {#each lines as l, n (n)}
        {#if lines.length > 1}
          <button type="button" class="legend-btn" style:--c={l.color} aria-pressed={!hidden.includes(id(l))} onclick={() => toggleSeries(id(l))}>
            <i></i>{#if l.icon}<Icon name={l.icon} />{/if}{l.name}
          </button>
        {:else}
          <span style:--c={l.color}><i></i>{#if l.icon}<Icon name={l.icon} />{/if}{l.name}</span>
        {/if}
      {/each}
      {#if help}<span>{help}</span>{/if}
    </div>
    <div class="actions">{@render side?.()}<button type="button" class="link" onclick={() => (asTable = !asTable)}>{asTable ? 'Show as chart' : 'Show as table'}</button></div>
  </div>
  {#if asTable}
    <div class="scroll tall"><table><thead><tr><th>Day</th>{#each visibleLines as l, n (n)}<th class="r">{l.name}</th>{/each}</tr></thead><tbody>{#each days as d, i (d)}<tr><td>{dayName(d)}</td>{#each visibleLines as l, n (n)}<td class="r">{show(l.values[i])}</td>{/each}</tr>{/each}</tbody></table></div>
  {:else}
    <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
    <div class="plot" bind:this={plotEl} bind:clientWidth={width} tabindex="0" role="img" aria-label="{label}, day by day. {help} Use the arrow, Home, or End keys to read a day, or show the table."
      onpointerenter={e => cacheRect(e.currentTarget)} onpointerdown={e => { cacheRect(e.currentTarget); point(e); }} onpointermove={point} onpointerleave={() => { at = undefined; plotLeft = null; }} onblur={() => (at = undefined)} onkeydown={key}>
      {#if width}
        <svg {width} height={H} aria-hidden="true">
          {#each { length: rows + 1 }, k (k)}<line class="grid" x1={L} x2={width - R} y1={y(k * step)} y2={y(k * step)} /><text x={L - 10} y={y(k * step) + 4} text-anchor="end">{show(k * step)}</text>{/each}
          {#each xTicks as t (t.i)}<text x={t.x} y={H - 6} text-anchor={t.i ? 'middle' : 'start'}>{t.label}</text>{/each}
          {#each series as s, n (n)}
            {#if s.area}<path d={s.area} fill={s.line.fill ?? "var(--x)"} opacity=".14" />{/if}
            {#if s.solid}<path d={s.solid} fill="none" stroke={s.line.color} stroke-width="2.25" stroke-linecap="round" />{/if}
            {#if s.dashed}<path d={s.dashed} fill="none" stroke={s.line.color} stroke-width="2.25" stroke-linecap="round" stroke-dasharray="1 5" />{/if}
          {/each}
          {#if at !== undefined}<line class="at" x1={x(at)} x2={x(at)} y1={T} y2={H - B} />{#each visibleLines as l, n (n)}<circle cx={x(at)} cy={y(l.values[at])} r="5" fill={l.color} />{/each}{/if}
        </svg>
      {/if}
      {#if at !== undefined}<div class="tip" style:left="{Math.max(0, x(at) > width / 2 ? x(at) - 214 : x(at) + 14)}px"><strong>{dayName(days[at])}{at === days.length - 1 ? ', so far' : ''}</strong>{#each visibleLines as l, n (n)}<div style:--c={l.color}><span><i></i>{l.name}</span><b>{show(l.values[at])}</b></div>{/each}</div>{/if}
    </div>
    <span class="sr" role="status">{at === undefined ? '' : `${dayName(days[at])}: ${visibleLines.map(l => `${l.name} ${show(l.values[at!])}`).join(', ')}`}</span>
  {/if}
</div>

<style>
  .legend-btn {
    display: inline-flex;
    align-items: center;
    gap: .5rem;
    min-height: 1.75rem;
    padding: 0 .45rem;
    margin-inline: -.45rem;
    border: 0;
    border-radius: var(--radius-xs);
    background: none;
    color: var(--soft);
    font-size: inherit;
    touch-action: manipulation;
  }
  .legend-btn:hover {
    color: var(--ink);
    background: var(--raised);
  }
  .legend-btn[aria-pressed="false"] {
    opacity: .48;
    text-decoration: line-through;
  }
  .tip b {
    font-variant-numeric: tabular-nums;
  }
  @media (max-width: 52rem) {
    .legend-btn {
      min-height: 2.75rem;
      padding: 0 .6rem;
    }
  }
</style>
