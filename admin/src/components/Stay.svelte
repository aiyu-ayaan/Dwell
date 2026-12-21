<!-- Typical time on a day: the dot is the middle, the bar ends where 9 of 10 people have stopped. -->
<script lang="ts">
  import type { Part, Platform } from '../lib/api';
  import { duration } from '../lib/words';
  import Plat from './Plat.svelte';
  let { parts, most }: { parts: Part[]; most?: number } = $props();
  const limit = $derived(Math.max(1, most ?? Math.max(1, ...parts.map(p => p.sum.most_time))));
  const pct = (v: number) => Math.min(100, Math.max(0, v / limit * 100));
</script>

<div class="spans">{#each parts as p (p.platform)}<div style:--c="var(--{p.platform})">
  <div class="line"><Plat on={p.platform as Platform} /><b class="num">{duration(p.sum.time)}</b></div>
  <div class="track" aria-hidden="true"><i style:width="{pct(p.sum.most_time)}%"></i><b style:left="{pct(p.sum.time)}%"></b></div>
  <span class="soft small">9 of 10 people stay below {duration(p.sum.most_time)}</span></div>{/each}</div>

<style>
  .num { font-variant-numeric: tabular-nums; }
</style>
