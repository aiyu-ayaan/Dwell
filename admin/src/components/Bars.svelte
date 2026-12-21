<!-- Rows with a bar behind the name. -->
<script lang="ts">
  import { number, percent } from '../lib/words';
  let { rows, total }: { rows: { name: string; note?: string; people: number }[]; total: number } = $props();
</script>

<ul class="bars">{#each rows as r, i (i)}<li><i style:width="{r.people / Math.max(1, total) * 100}%"></i><span>{r.name}{#if r.note}<small class="dev">{r.note}</small>{/if}</span><b>{number(r.people)}</b><span class="soft">{percent(r.people, total)}</span></li>{/each}</ul>
