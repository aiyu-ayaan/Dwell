<!-- Rows with a bar behind the name. -->
<script lang="ts">
  import { number } from '../lib/words';
  let { rows, total }: { rows: { name: string; people: number }[]; total: number } = $props();
</script>

<ul class="bars">{#each rows as r (r.name)}<li><i style:width="{r.people / Math.max(1, total) * 100}%"></i><span>{r.name}</span><b>{number(r.people)}</b><span class="soft">{Math.round(r.people / Math.max(1, total) * 100)}%</span></li>{/each}</ul>
