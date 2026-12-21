<script lang="ts">
  import { onMount } from 'svelte';
  import type { Overview, Part, Platform, Usage } from '../lib/api';
  import { csv, download } from '../lib/csv';
  import { dayName, newest, number, percent, PLATFORM, sayEvent } from '../lib/words';
  import type { Context } from './Shell.svelte';
  import AppTag from './AppTag.svelte';
  import Bars from './Bars.svelte';
  import Blank from './Blank.svelte';
  import Funnel from './Funnel.svelte';
  import Heat from './Heat.svelte';
  import Icons from './Icons.svelte';
  import Load from './Load.svelte';
  import Plat from './Plat.svelte';
  import Stay from './Stay.svelte';
  let { data, apps, app, days, platform, query }: Context & { data: Usage | null } = $props();
  const TABS = [['events', 'What people do'], ['retention', 'Who comes back'], ['funnels', 'Where people stop'], ['versions', 'Versions'], ['time', 'Time spent']] as const;
  const BACK = ['After 1 day', '7 days', '30 days'];
  let tab = $state<(typeof TABS)[number][0]>('events'), list = $state<HTMLElement>();
  onMount(() => { const want = location.hash.slice(6); tab = TABS.find(([id]) => id === want)?.[0] ?? 'events'; });
  function open(i: number, focus = false) { tab = TABS[i][0]; history.replaceState(null, '', `${location.pathname}${location.search}#view-${tab}`); if (focus) (list?.children[i] as HTMLElement).focus(); }
  function key(e: KeyboardEvent) { const d = { ArrowLeft: -1, ArrowRight: 1 }[e.key]; if (d) { e.preventDefault(); open((TABS.findIndex(([id]) => id === tab) + d + TABS.length) % TABS.length, true); } }
  const find = (id: number) => apps.find(a => a.id === id), nameOf = (id: number) => find(id)?.name ?? 'A deleted app';
  const inApp = (id: number) => data?.app_people.find(p => p.app === id)?.people ?? 0;
  const groups = $derived.by(() => {
    const all = new Map<string, Usage['versions']>();
    for (const v of data?.versions ?? []) { const k = `${v.app} ${v.platform}`; all.set(k, [...all.get(k) ?? [], v]); }
    return [...all.values()].flatMap(list => { const last = newest(list.map(v => v.version)), sum = list.reduce((n, v) => n + v.people, 0); return list.map(v => ({ ...v, latest: v.version === last, share: percent(v.people, sum) })); });
  });
  const perApp = (o: Overview | null): Part[] => (o ? app ? o.platforms : o.apps : []).filter(p => p.sum.people);
  function save() {
    if (!data) return;
    const sheets = {
      events: () => [['App', 'What they did', 'Name for developers', 'Used on', 'People', 'Times'], ...data.actions.map(a => [nameOf(a.app), sayEvent(a.name), a.name, a.platforms.map(p => PLATFORM[p]).join(' '), a.people, a.times])],
      retention: () => [['Week', 'New people', ...BACK.map(b => `${b}, percent`)], ...data.weeks.map(w => [w.week, w.people, ...w.back])],
      versions: () => [['App', 'Used on', 'Version', 'People'], ...data.versions.map(v => [nameOf(v.app), PLATFORM[v.platform], v.version, v.people])],
    };
    if (tab in sheets) download(`dwell-${tab}-${data.first}-to-${data.last}.csv`, csv(sheets[tab as keyof typeof sheets]()));
  }
</script>

{#if !data || !data.people && !data.life.quiet}
  <Blank icon="reports" title="Nothing here in these days" text="Once people use a connected app, you see here what they do. Choose more days, or all devices, at the top." />
{:else}
  <div class="line"><p class="soft">{dayName(data.first)} to {dayName(data.last)}</p>{#if ['events', 'retention', 'versions'].includes(tab)}<button class="button" onclick={save}>Download as a spreadsheet</button>{/if}</div>
  <div class="tabs" role="tablist" aria-label="Reports" bind:this={list}>{#each TABS as [id, name], i (id)}<button role="tab" aria-selected={tab === id} aria-controls="view" tabindex={tab === id ? 0 : -1} onclick={() => open(i)} onkeydown={key}>{name}</button>{/each}</div>
  <div class="stack" id="view" role="tabpanel" aria-label={TABS.find(([id]) => id === tab)![1]}>
    {#if tab === 'events'}
      <section class="card"><header><h2>How often do people use it?</h2></header><dl class="defs">
        <div><dt>In the last {days} days</dt><dd>{number(data.people)}<small>people used it</small></dd></div>
        <div><dt>On a normal day</dt><dd>{number(data.normal_day)}<small>people use it</small></dd></div>
        <div><dt>Out of 100 people</dt><dd>{data.people ? Math.round(data.normal_day / data.people * 100) : 0}<small>use it on a normal day</small></dd></div></dl></section>
      <section class="card"><header><h2>What do people do?</h2><p class="soft small">Each person counts once, however often they do it</p></header>
        <div class="scroll"><table><thead><tr><th>What they did</th>{#if !app}<th>App</th>{/if}<th>Used on</th><th class="r">People</th><th class="r">Share of people</th><th class="r">Times</th></tr></thead>
          <tbody>{#each data.actions as a (a.app + a.name)}<tr><td>{sayEvent(a.name)}<code class="dev">{a.name}</code></td>{#if !app}<td><AppTag app={find(a.app)} /></td>{/if}<td><Icons on={a.platforms} /></td><td class="r"><strong>{number(a.people)}</strong></td><td class="r">{percent(a.people, inApp(a.app))}</td><td class="r">{number(a.times)}</td></tr>{/each}</tbody></table></div>
        {#if !app}<footer>The share counts the people of that app.</footer>{/if}</section>
    {:else if tab === 'retention'}
      <section class="card"><header><h2>Do new people come back?</h2><p class="soft small">Out of 100 people who first opened {app?.name ?? 'an app'}{platform ? ` on ${PLATFORM[platform]}` : ''} in that week, how many were there again on that day. Always the last 8 weeks</p></header>
        {#if data.weeks.length}<Heat cols={BACK} rows={data.weeks.map(w => ({ name: `Week of ${dayName(w.week).slice(4)}`, values: w.back, people: w.people }))}>{#snippet name(r)}{r.name}<small class="dev">{number(r.people)} new</small>{/snippet}</Heat>{:else}<p class="soft">Nobody was new in the last 8 weeks.</p>{/if}</section>
      <div class="row32">
        <section class="card"><header><h2>New or already known?</h2><p class="soft small">Everyone who used it in the last {days} days</p></header>
          <Bars total={data.people} rows={[{ name: 'Already used it before', people: data.life.known }, { name: 'New', people: data.life.fresh }, { name: 'Came back after a long break', people: data.life.back }]} />
          <footer>{number(data.life.quiet)} people used it in the {days} days before, but not since. Dwell cannot see if they removed the app.</footer></section>
        <section class="card"><header><h2>Who comes back most?</h2><p class="soft small">{app ? 'Web, desktop and Android compared' : 'Each app on its own'}</p></header>
          <Load path="/reports?{query}" small>{#snippet children(o: Overview | null)}<Heat cols={BACK} rows={perApp(o).map(p => ({ name: app ? PLATFORM[p.platform as Platform] : nameOf(p.app), values: p.sum.back, part: p }))}>{#snippet name(r)}{#if app}<Plat on={r.part.platform as Platform} />{:else}<AppTag app={find(r.part.app)} />{/if}{/snippet}</Heat>{/snippet}</Load></section>
      </div>
    {:else if tab === 'funnels'}
      {#each (app ? [app] : apps).filter(a => data.actions.filter(x => x.app === a.id).length > 1) as a (a.id)}<Funnel app={a} names={data.actions.filter(x => x.app === a.id).map(x => x.name)} {days} {platform} titled={!app} />
      {:else}<Blank icon="reports" title="Too little to compare" text="This needs an app in which people do at least two different things." />{/each}
    {:else if tab === 'versions'}
      <section class="card"><header><h2>Which version do people have?</h2><p class="soft small">The one they used last. Not everyone updates at once</p></header>
        <div class="scroll"><table><thead><tr>{#if !app}<th>App</th>{/if}<th>Used on</th><th>Version</th><th class="r">People</th><th class="r">Share</th></tr></thead>
          <tbody>{#each groups as v (`${v.app} ${v.platform} ${v.version}`)}<tr>{#if !app}<td><AppTag app={find(v.app)} /></td>{/if}<td><Plat on={v.platform} /></td><td>{v.version || 'Not known'}{#if v.latest && v.version}{' '}<span class="chip">Latest</span>{/if}</td><td class="r">{number(v.people)}</td><td class="r">{v.share}</td></tr>{/each}</tbody></table></div>
        <footer>“Latest” is the newest version that somebody uses. A control can hold back something new from old versions.</footer></section>
    {:else}
      <section class="card"><header><h2>How long do people stay?</h2><p class="soft small">Typical time on a day they use it</p></header>
        {#if app}<Load path="/reports?{query}" small>{#snippet children(o: Overview | null)}<Stay parts={o?.platforms ?? []} />{/snippet}</Load>
        {:else}{#each apps.filter(a => inApp(a.id)) as a (a.id)}<h3><AppTag app={a} /></h3><Load path="/reports?days={days}&app={a.id}{platform ? `&platform=${platform}` : ''}" small>{#snippet children(o: Overview | null)}<Stay parts={o?.platforms ?? []} />{/snippet}</Load>{/each}{/if}
        <footer>The dot is the typical time: half of the people stay shorter, half longer. The bar ends where 9 of 10 people have stopped. Time is counted between things people do. A break of more than 5 minutes is left out, and so is the time after the last thing, so the real time is rather longer.</footer></section>
    {/if}
  </div>
{/if}
