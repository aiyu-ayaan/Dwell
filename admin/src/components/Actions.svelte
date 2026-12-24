<!-- Everything people do, to sort and to search. Each row opens one of them. -->
<script lang="ts">
  import type { App, Platform, Usage } from '../lib/api';
  import { change, decimal, number, percent, PLATFORM, sayEvent } from '../lib/words';
  import Delta from './Delta.svelte';
  import Icon from './Icon.svelte';
  import Icons from './Icons.svelte';
  import Trend from './Trend.svelte';
  type Row = Usage['actions'][number];
  let { app, rows, people, platform, to }: { app: App; rows: Row[]; /** Everybody in the app. */ people: number; platform: Platform | undefined; to: (path: string, app?: number) => string } = $props();
  const FEW = 10, each = (r: Row) => r.times / Math.max(1, r.people), more = (r: Row) => change(r.people, r.people_before);
  const COLUMNS: { id: string; name: string; help: string; wide?: true; of: (r: Row) => number }[] = [
    { id: 'people', name: 'People', help: 'Who did it at least once', of: r => r.people }, { id: 'share', name: 'Share', help: 'Out of everybody who used the app', of: r => r.people / Math.max(1, people) },
    { id: 'change', name: 'Change', help: 'People, compared with the same number of days before', of: r => more(r) ?? -Infinity },
    { id: 'times', name: 'Times', help: 'How often it was done', wide: true, of: r => r.times }, { id: 'each', name: 'Per person', help: 'How often one person did it, on average', wide: true, of: each }];
  let sort = $state('people'), down = $state(true), typed = $state(''), all = $state(false);
  const found = $derived(rows.filter(r => `${sayEvent(r.name, app)} ${r.name}`.toLowerCase().includes(typed.trim().toLowerCase())));
  const sorted = $derived.by(() => { const of = COLUMNS.find(c => c.id === sort)!.of; return [...found].sort((a, b) => (of(b) - of(a) || b.people - a.people || 0) * (down ? 1 : -1)); });
  const by = (id: string) => { if (sort === id) down = !down; else { sort = id; down = true; } };
</script>

{#if rows.length > FEW}
  <div class="tools">
    <label class="sr" for="find-action">Find something people do</label>
    <input id="find-action" type="search" placeholder="Search" bind:value={typed} autocomplete="off" />
    {#if typed}<button type="button" class="link" onclick={() => (typed = '')}>Clear</button>{/if}
  </div>
{/if}
<div class="scroll"><table class="hits"><thead><tr><th scope="col">What people do</th><th scope="col" class="wide">Used on</th><th scope="col" class="wide">Trend</th>
    {#each COLUMNS as c (c.id)}<th scope="col" class={['r', c.wide && 'wide']} aria-sort={sort === c.id ? (down ? 'descending' : 'ascending') : 'none'}><button type="button" title={c.help} onclick={() => by(c.id)}>{c.name}{#if sort === c.id}<Icon name={down ? 'down' : 'up'} />{/if}</button></th>{/each}</tr></thead>
  <tbody>{#each all || typed ? sorted : sorted.slice(0, FEW) as r (r.name)}
    <tr><td><a href={to(`/reports/event/?${new URLSearchParams({ name: r.name })}`)}>{sayEvent(r.name, app)}</a><code class="dev">{r.name}</code></td>
      <td class="wide">{#if platform}{PLATFORM[platform]}{:else}<Icons on={r.platforms} />{/if}</td><td class="wide"><Trend values={r.days} /></td>
      <td class="r"><strong>{number(r.people)}</strong></td><td class="r soft">{percent(r.people, people)}</td><td class="r">{#if r.people_before >= 5}<Delta value={more(r)} />{:else}<span class="soft">{r.people_before ? `was ${r.people_before}` : 'New'}</span>{/if}</td>
      <td class="r wide">{number(r.times)}</td><td class="r wide">{decimal(Math.round(each(r) * 10) / 10)}</td></tr>
  {:else}<tr><td colspan="8" class="soft">Nothing has this name.</td></tr>{/each}</tbody></table></div>
{#if !typed && rows.length > FEW}<div><button type="button" class="button" aria-expanded={all} onclick={() => (all = !all)}>{all ? `Show only ${FEW}` : `Show all ${rows.length}`}</button></div>{/if}
