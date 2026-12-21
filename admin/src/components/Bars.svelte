<!-- Rows with a bar behind the name. With `href` the whole row is a link. -->
<script lang="ts">
  import { number, percent } from '../lib/words';
  let { rows, total }: { rows: { name: string; note?: string; people: number; href?: string }[]; total: number } = $props();
</script>

<ul class="bars">{#each rows as r, i (i)}<li><i style:width="{r.people / Math.max(1, total) * 100}%"></i><span>{#if r.href}<a href={r.href}>{r.name}</a>{:else}{r.name}{/if}{#if r.note}<small class="dev">{r.note}</small>{/if}</span><b>{number(r.people)}</b><span class="soft">{percent(r.people, total)}</span></li>{/each}</ul>
