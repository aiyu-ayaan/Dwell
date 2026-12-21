<!-- Rows with a bar behind the name. With `href` the whole row is a link. -->
<script lang="ts">
  import { number, percent } from '../lib/words';
  let { rows, total }: { rows: { name: string; note?: string; people: number; href?: string }[]; total: number } = $props();
  const share = (n: number) => Math.min(100, Math.max(0, n / Math.max(1, total) * 100));
</script>

<ul class="bars">{#each rows as r, i (i)}<li><i style:width="{share(r.people)}%"></i><span>{#if r.href}<a href={r.href}>{r.name}</a>{:else}{r.name}{/if}{#if r.note}<small class="dev">{r.note}</small>{/if}</span><b class="num">{number(r.people)}</b><span class="soft num">{percent(r.people, total)}</span></li>{/each}</ul>

<style>
  .num { font-variant-numeric: tabular-nums; }
</style>
