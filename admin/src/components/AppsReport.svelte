<!-- Reports of all apps: one card for each app, with what people do most there. A card opens the dashboard of the app. -->
<script lang="ts">
  import type { App, Overview, Usage } from '../lib/api';
  import { change, number, sayEvent } from '../lib/words';
  import type { Context } from './Shell.svelte';
  import AppTag from './AppTag.svelte';
  import Bars from './Bars.svelte';
  import Delta from './Delta.svelte';
  import FieldEditor from './FieldEditor.svelte';
  import Icon from './Icon.svelte';
  import Icons from './Icons.svelte';
  import Mark from './Mark.svelte';
  import Trend from './Trend.svelte';
  let { data, all, apps, owner, days, platform, to }: Context & { data: Usage | null; all: Overview | null } = $props();
  const FEW = 3;
  let editor: FieldEditor;
  const part = (a: App) => all?.apps.find(p => p.app === a.id), people = (a: App) => part(a)?.sum.people ?? 0;
  const actions = (a: App) => data?.actions.filter(x => x.app === a.id) ?? [];
  const used = $derived(apps.filter(people).sort((a, b) => people(b) - people(a))), quiet = $derived(apps.filter(a => !people(a))), mine = $derived(apps.filter(a => a.role !== 'viewer'));
</script>

<div class="line"><p class="soft">Choose an app to open its dashboard</p>
  <div class="actions">{#if mine.length}<button class="button main" onclick={() => editor.write()}><Icon name="plus" />Add custom field</button>{/if}{#if owner}<a class="button" href="/add/">Add app</a>{/if}</div></div>
{#if used.length}<ul class="tiles">{#each used as a (a.id)}{@const s = part(a)!}{@const did = actions(a)}
  <li class="card"><header class="line"><h2 class="with"><Mark app={a} /><a href={to('/reports/', a.id)}>{a.name}</a></h2><Icons on={a.platforms.filter(p => !platform || p === platform)} /></header>
    <div class="line"><p class="answer"><strong>{number(s.sum.people)}</strong> {s.sum.people === 1 ? 'person' : 'people'} {#if s.sum.before.people >= 5}<Delta value={change(s.sum.people, s.sum.before.people)} />{/if}</p><Trend values={s.days.people} /></div>
    <Bars total={s.sum.people} rows={did.slice(0, FEW).map(x => ({ name: sayEvent(x.name), people: x.people }))} />
    <footer class="line"><span>{did.length > FEW ? `and ${did.length - FEW} more` : ''}</span><span class="with">Open dashboard<Icon name="next" /></span></footer></li>{/each}</ul>
{:else}<p class="soft">Nobody used an app in the last {days} days.</p>{/if}
{#if quiet.length}<section class="card"><header><h2>Nobody in these days</h2></header><ul class="rows">{#each quiet as a (a.id)}<li class="line"><AppTag app={a} />{#if a.connected.length}<a class="link" href={to('/reports/', a.id)}>Open</a>{:else if owner}<a class="button" href="/add/?connect={a.id}">Connect it</a>{:else}<span class="soft">Not connected yet</span>{/if}</li>{/each}</ul></section>{/if}
<FieldEditor bind:this={editor!} apps={mine} reload={(a, key) => location.assign(`${to(`/reports/?${new URLSearchParams({ field: key ?? '' })}`, a.id)}#view-fields`)} />
