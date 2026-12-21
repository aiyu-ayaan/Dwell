<!-- Typical time on a day: the dot is the middle, the bar ends where 9 of 10 people have stopped. -->
<script lang="ts">
  import type { Part, Platform } from '../lib/api';
  import { duration } from '../lib/words';
  import Plat from './Plat.svelte';
  let { parts, most = Math.max(1, ...parts.map(p => p.sum.most_time)) }: { parts: Part[]; most?: number } = $props();
</script>

<div class="spans">{#each parts as p (p.platform)}<div style:--c="var(--{p.platform})">
  <div class="line"><Plat on={p.platform as Platform} /><b>{duration(p.sum.time)}</b></div>
  <div class="track" aria-hidden="true"><i style:width="{p.sum.most_time / most * 100}%"></i><b style:left="{p.sum.time / most * 100}%"></b></div>
  <span class="soft small">9 of 10 people stay below {duration(p.sum.most_time)}</span></div>{/each}</div>
