<!-- One line, day by day. The table form holds the same numbers. -->
<script lang="ts">
  import { dayName, number } from '../lib/words';
  let { days, label }: { days: { day: string; value: number }[]; label: string } = $props();
  const H = 240, L = 48, R = 12, T = 10, B = 26;
  let width = $state(0), at = $state<number>(), asTable = $state(false);
  // Round steps that give up to five lines.
  const step = $derived.by(() => { const most = Math.max(4, ...days.map(d => d.value)), e = 10 ** Math.floor(Math.log10(most / 4)); return [1, 2, 5, 10].map(k => k * e).find(s => s * 5 >= most)!; });
  const lines = $derived(Math.ceil(Math.max(4, ...days.map(d => d.value)) / step));
  const x = (i: number) => L + i * (width - L - R) / Math.max(1, days.length - 1);
  const y = (v: number) => T + (1 - v / (step * lines)) * (H - T - B);
  const every = $derived(Math.ceil(days.length / Math.max(2, Math.floor(width / 110))));
  const clamp = (i: number) => Math.max(0, Math.min(days.length - 1, i));
  const point = (e: PointerEvent & { currentTarget: HTMLElement }) => (at = clamp(Math.round((e.clientX - e.currentTarget.getBoundingClientRect().left - L) / (width - L - R) * (days.length - 1))));
  function key(e: KeyboardEvent) {
    const d = { ArrowLeft: -1, ArrowRight: 1 }[e.key];
    if (d) { e.preventDefault(); at = clamp((at ?? days.length - 1) + (at === undefined ? 0 : d)); } else if (e.key === 'Escape') at = undefined;
  }
</script>

<div class="chart">
  <button class="link" onclick={() => (asTable = !asTable)}>{asTable ? 'Show as chart' : 'Show as table'}</button>
  {#if asTable}
    <div class="scroll tall"><table><thead><tr><th>Day</th><th class="r">{label}</th></tr></thead><tbody>{#each days as d (d.day)}<tr><td>{dayName(d.day)}</td><td class="r">{number(d.value)}</td></tr>{/each}</tbody></table></div>
  {:else}
    <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
    <div class="plot" bind:clientWidth={width} tabindex="0" role="img" aria-label="{label}, day by day. Use the arrow keys to read a day, or show the table."
      onpointermove={point} onpointerdown={point} onpointerleave={() => (at = undefined)} onblur={() => (at = undefined)} onkeydown={key}>
      {#if width}
        <svg {width} height={H} aria-hidden="true">
          {#each { length: lines + 1 }, k (k)}<line class="grid" x1={L} x2={width - R} y1={y(k * step)} y2={y(k * step)} /><text x={L - 10} y={y(k * step) + 4} text-anchor="end">{number(k * step)}</text>{/each}
          {#each days as d, i (d.day)}{#if i % every === 0 && (i === 0 || x(i) < width - 60)}<text x={x(i)} y={H - 6} text-anchor={i ? 'middle' : 'start'}>{dayName(d.day).slice(4)}</text>{/if}{/each}
          <polyline points={days.map((d, i) => `${x(i)},${y(d.value)}`).join(' ')} />
          {#if at !== undefined}<line class="at" x1={x(at)} x2={x(at)} y1={T} y2={H - B} /><circle cx={x(at)} cy={y(days[at].value)} r="5" />{/if}
        </svg>
      {/if}
      {#if at !== undefined}<div class="tip" style:left="{x(at) > width / 2 ? x(at) - 170 : x(at) + 14}px"><span>{dayName(days[at].day)}</span><strong>{number(days[at].value)}</strong></div>{/if}
    </div>
    <span class="sr" role="status">{at === undefined ? '' : `${dayName(days[at].day)}: ${number(days[at].value)}`}</span>
  {/if}
</div>
