<!-- Lines, day by day, until today, which is not over and therefore dashed. The table form holds the same numbers. -->
<script lang="ts" module>
  export type Line = { name: string; color: string; icon?: Platform; values: number[] };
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
  // Round steps that give up to five lines.
  const most = $derived(Math.max(least, ...lines.flatMap(l => l.values)));
  const step = $derived.by(() => { const e = 10 ** Math.floor(Math.log10(most / 4)); return [1, 2, 5, 10].map(k => k * e).find(s => s * 5 >= most)!; });
  const rows = $derived(Math.ceil(most / step)), L = $derived(18 + 7 * Math.max(...Array.from({ length: rows + 1 }, (_, k) => show(k * step).length)));
  const x = (i: number) => L + i * (width - L - R) / Math.max(1, days.length - 1);
  const y = (v: number) => T + (1 - v / (step * rows)) * (H - T - B);
  const every = $derived(Math.ceil(days.length / Math.max(2, Math.floor(width / 110))));
  const clamp = (i: number) => Math.max(0, Math.min(days.length - 1, i));
  const point = (e: PointerEvent & { currentTarget: HTMLElement }) => (at = clamp(Math.round((e.clientX - e.currentTarget.getBoundingClientRect().left - L) / (width - L - R) * (days.length - 1))));
  function key(e: KeyboardEvent) {
    const d = { ArrowLeft: -1, ArrowRight: 1 }[e.key];
    if (d) { e.preventDefault(); at = clamp((at ?? days.length - 1) + (at === undefined ? 0 : d)); } else if (e.key === 'Escape') at = undefined;
  }
</script>

<div class="chart">
  <div class="line">
    <div class="legend">{#each lines as l (l)}<span style:--c={l.color}><i></i>{#if l.icon}<Icon name={l.icon} />{/if}{l.name}</span>{/each}{#if help}<span>{help}</span>{/if}</div>
    <div class="actions">{@render side?.()}<button class="link" onclick={() => (asTable = !asTable)}>{asTable ? 'Show as chart' : 'Show as table'}</button></div>
  </div>
  {#if asTable}
    <div class="scroll tall"><table><thead><tr><th>Day</th>{#each lines as l (l)}<th class="r">{l.name}</th>{/each}</tr></thead><tbody>{#each days as d, i (d)}<tr><td>{dayName(d)}</td>{#each lines as l (l)}<td class="r">{show(l.values[i])}</td>{/each}</tr>{/each}</tbody></table></div>
  {:else}
    <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
    <div class="plot" bind:clientWidth={width} tabindex="0" role="img" aria-label="{label}, day by day. {help} Use the arrow keys to read a day, or show the table."
      onpointermove={point} onpointerdown={point} onpointerleave={() => (at = undefined)} onblur={() => (at = undefined)} onkeydown={key}>
      {#if width}
        <svg {width} height={H} aria-hidden="true">
          {#each { length: rows + 1 }, k (k)}<line class="grid" x1={L} x2={width - R} y1={y(k * step)} y2={y(k * step)} /><text x={L - 10} y={y(k * step) + 4} text-anchor="end">{show(k * step)}</text>{/each}
          {#each days as d, i (d)}{#if i % every === 0 && (i === 0 || x(i) < width - 40)}<text x={x(i)} y={H - 6} text-anchor={i ? 'middle' : 'start'}>{dayName(d).slice(4)}</text>{/if}{/each}
          {#each lines.toReversed() as l (l)}{@const points = l.values.map((v, i): [number, number] => [x(i), y(v)])}{@const parts = curve(points)}{@const d = `M${points[0]}${parts.slice(0, -1).join('')}`}
            {#if l === lines[0]}<path d="{d}{parts.at(-1) ?? ''}L{x(days.length - 1)},{y(0)}L{x(0)},{y(0)}Z" fill={l.color} opacity=".07" />{/if}
            <path {d} fill="none" stroke={l.color} stroke-width="2" stroke-linecap="round" />{#if parts.length}<path d="M{points.at(-2)}{parts.at(-1)}" fill="none" stroke={l.color} stroke-width="2" stroke-dasharray="3 4" />{/if}{/each}
          {#if at !== undefined}<line class="at" x1={x(at)} x2={x(at)} y1={T} y2={H - B} />{#each lines as l (l)}<circle cx={x(at)} cy={y(l.values[at])} r="5" fill={l.color} />{/each}{/if}
        </svg>
      {/if}
      {#if at !== undefined}<div class="tip" style:left="{Math.max(0, x(at) > width / 2 ? x(at) - 214 : x(at) + 14)}px"><strong>{dayName(days[at])}{at === days.length - 1 ? ', so far' : ''}</strong>{#each lines as l (l)}<div style:--c={l.color}><span><i></i>{l.name}</span><b>{show(l.values[at])}</b></div>{/each}</div>{/if}
    </div>
    <span class="sr" role="status">{at === undefined ? '' : `${dayName(days[at])}: ${lines.map(l => `${l.name} ${show(l.values[at!])}`).join(', ')}`}</span>
  {/if}
</div>
