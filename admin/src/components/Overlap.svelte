<!-- Which things one person uses. Each person is in one row, so the rows add up. -->
<script lang="ts">
  import type { App, Path, Platform } from '../lib/api';
  import { number, percent, PLATFORM } from '../lib/words';
  import { sets } from '../lib/paths';
  import Icon from './Icon.svelte';
  import Mark from './Mark.svelte';
  let { paths, kinds }: { paths: Path[]; kinds: Platform[] | App[] } = $props();
  const list = $derived(kinds.map(k => typeof k === 'string' ? { id: k as string, name: PLATFORM[k], platform: k, app: undefined } : { id: String(k.id), name: k.name, platform: undefined, app: k }));
  const rows = $derived(sets(paths, list.map(k => k.id)).filter(r => r.path.length)), total = $derived(rows.reduce((n, r) => n + r.people, 0));
  const said = (path: string[]) => { const on = list.filter(k => path.includes(k.id)); return on.length > 2 && on.length === list.length ? `All ${on.length === 3 ? 'three' : on.length}` : on.map(k => k.name).join(' and ') + (on.length === 1 && list.length > 1 ? ' only' : ''); };
</script>

<ul class="bars mix">{#each rows.slice(0, 12) as r (r.path.join())}
  <li style:--k={list.length}><i style:width="{Math.min(100, Math.max(0, r.people / Math.max(1, rows[0]?.people ?? 1) * 100))}%"></i>
    <span class="cells" aria-hidden="true">{#each list as k (k.id)}<span>{#if !r.path.includes(k.id)}<em></em>{:else if k.platform}<Icon name={k.platform} />{:else}<Mark app={k.app!} tiny />{/if}</span>{/each}</span>
    <span>{said(r.path)}</span><b class="num">{number(r.people)}</b><span class="soft num">{percent(r.people, total)}</span></li>{/each}</ul>

<style>
  .num { font-variant-numeric: tabular-nums; }
</style>
