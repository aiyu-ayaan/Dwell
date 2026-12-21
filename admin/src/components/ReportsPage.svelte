<!-- Five questions with their answers. The one that is open shows how the answer comes about. -->
<script lang="ts">
  import { onMount } from 'svelte';
  import type { Overview, Part, Platform, Usage } from '../lib/api';
  import { csv, download } from '../lib/csv';
  import { dayName, duration, newest, number, outOf, PLATFORM, sayEvent } from '../lib/words';
  import type { Context } from './Shell.svelte';
  import AppTag from './AppTag.svelte';
  import Bars from './Bars.svelte';
  import Blank from './Blank.svelte';
  import Funnel from './Funnel.svelte';
  import Heat from './Heat.svelte';
  import Load from './Load.svelte';
  import Plat from './Plat.svelte';
  import Stay from './Stay.svelte';
  let { data, all, apps, app, days, platform, to }: Context & { data: Usage | null; all: Overview | null } = $props();
  const TABS = [['events', 'What do people do?'], ['retention', 'Do they come back?'], ['funnels', 'Where do they stop?'], ['versions', 'Do they update?'], ['time', 'How long do they stay?']] as const;
  type Tab = (typeof TABS)[number][0];
  const BACK = ['After 1 day', '7 days', '30 days'];
  let tab = $state<Tab>('events'), list = $state<HTMLElement>(), view = $state<HTMLElement>(), names = $state(false), open = $state<Record<string, boolean>>({});
  onMount(() => { const want = location.hash.slice(6); tab = TABS.find(([id]) => id === want)?.[0] ?? 'events'; });
  function choose(i: number, focus = false) {
    tab = TABS[i][0]; history.replaceState(null, '', `${location.pathname}${location.search}#view-${tab}`);
    if (focus) (list?.children[i] as HTMLElement).focus();
    // On a phone the answer would open below the screen.
    else if (view && view.getBoundingClientRect().top > innerHeight * .6) view.scrollIntoView();
  }
  function key(e: KeyboardEvent) { const d = { ArrowLeft: -1, ArrowRight: 1 }[e.key]; if (d) { e.preventDefault(); choose((TABS.findIndex(([id]) => id === tab) + d + TABS.length) % TABS.length, true); } }
  const find = (id: number) => apps.find(a => a.id === id), nameOf = (id: number) => find(id)?.name ?? 'A deleted app';
  const inApp = (id: number) => data?.app_people.find(p => p.app === id)?.people ?? 0;
  const used = $derived((app ? [app] : apps).filter(a => inApp(a.id)).sort((a, b) => inApp(b.id) - inApp(a.id)));
  const back = $derived(all?.all.sum.back ?? []);
  const parts = $derived((all ? app ? all.platforms : all.apps : []).filter(p => p.sum.people));

  const actions = (id: number) => data!.actions.filter(a => a.app === id);
  function noteOf(a: Usage['actions'][number]) {
    const some = !platform && a.platforms.length < (find(a.app)?.connected.length ?? 0);
    return [names && a.name, `${number(a.times)} ${a.times === 1 ? 'time' : 'times'}`, some && `only on ${a.platforms.map(p => PLATFORM[p]).join(' and ')}`].filter(Boolean).join(', ');
  }
  /** People are counted for each app and device, never together: somebody with two devices would count twice. */
  const groups = $derived.by(() => {
    const by = new Map<string, Usage['versions']>();
    for (const v of data?.versions ?? []) { const k = `${v.app} ${v.platform}`; by.set(k, [...by.get(k) ?? [], v]); }
    return [...by.values()].map(versions => { const last = newest(versions.map(v => v.version)); return { app: versions[0].app, platform: versions[0].platform, last, versions, people: versions.reduce((n, v) => n + v.people, 0), fresh: versions.find(v => v.version === last)?.people ?? 0 }; });
  });

  /** The short answer to each question, and what it means. */
  const answers = $derived.by((): Record<Tab, [string, string]> => {
    // Opening the app says little, everybody does that.
    const top = data?.actions.reduce<Usage['actions'][number] | undefined>((best, a) => a.people < inApp(a.app) && a.people > (best?.people ?? 0) ? a : best, undefined) ?? data?.actions[0];
    const big = groups.reduce<(typeof groups)[number] | undefined>((best, g) => g.people > (best?.people ?? 0) ? g : best, undefined);
    return {
      events: top ? [sayEvent(top.name), `${outOf(top.people, inApp(top.app))} people did this${app ? '' : ` in ${nameOf(top.app)}`}`] : ['Nothing yet', 'in these days'],
      retention: typeof back[1] === 'number' ? [`${back[1]} of 100`, 'new people are back after 7 days'] : ['Too early to say', 'nobody has been here for 7 days'],
      funnels: ['Choose the steps', 'and see how many get through'],
      versions: big ? [outOf(big.fresh, big.people), `have the newest version${app ? '' : ` of ${nameOf(big.app)}`} on ${PLATFORM[big.platform]}`] : ['Not known', 'no app sent its version'],
      time: all?.all.sum.people ? [duration(all.all.sum.time), 'is typical for one day'] : ['Nothing yet', 'in these days'],
    };
  });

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

{#snippet more(key: string, count: number, few: number)}{#if count > few}<div><button class="button" aria-expanded={!!open[key]} onclick={() => (open[key] = !open[key])}>{open[key] ? `Show only ${few}` : `Show all ${count}`}</button></div>{/if}{/snippet}

{#if !data || !data.people && !data.life.quiet}
  <Blank icon="reports" title="Nothing here in these days" text="Once people use a connected app, you see here what they do. Choose more days, or all devices, at the top." />
{:else}
  <p class="say">{number(data.people)} {data.people === 1 ? 'person' : 'people'} used {app?.name ?? 'your apps'}{platform ? ` on ${PLATFORM[platform]}` : ''} in the last {days} days. On a normal day it is {number(data.normal_day)}. <span class="soft">Choose a question to see more.</span></p>
  <div class="asks" role="tablist" aria-label="Questions" bind:this={list}>{#each TABS as [id, name], i (id)}<button role="tab" aria-selected={tab === id} aria-controls="view" tabindex={tab === id ? 0 : -1} onclick={() => choose(i)} onkeydown={key}><span>{name}</span><strong>{answers[id][0]}</strong><small>{answers[id][1]}</small></button>{/each}</div>
  <div class="stack" id="view" role="tabpanel" aria-label={TABS.find(([id]) => id === tab)![1]} bind:this={view}>
    <div class="line"><p class="soft small">{tab === 'retention' ? 'New people of the last weeks' : `${dayName(data.first)} to ${dayName(data.last)}`}</p>{#if ['events', 'retention', 'versions'].includes(tab)}<button class="button" onclick={save}>Download as a spreadsheet</button>{/if}</div>
    {#if tab === 'events'}
      <div class={app ? 'stack' : 'two'}>{#each used as a (a.id)}{@const did = actions(a.id)}{@const few = app ? 12 : 6}
        <section class="card"><header><h2>{#if app}What people do most{:else}<AppTag app={a} />{/if}</h2><p class="soft small">How many of the {number(inApp(a.id))} people did it. Choose a line to see more</p></header>
          <Bars total={inApp(a.id)} rows={did.slice(0, open[a.id] ? undefined : few).map(x => ({ name: sayEvent(x.name), note: noteOf(x), people: x.people, href: to(`/reports/event/?${new URLSearchParams({ name: x.name })}`, a.id) }))} />
          {@render more(String(a.id), did.length, few)}</section>
      {:else}<p class="soft">Nobody did anything in these days.</p>{/each}</div>
      <div class="checks"><label><input type="checkbox" bind:checked={names} />Show the names that developers use</label></div>
    {:else if tab === 'retention'}
      <div class="row32">
        <section class="card"><header><h2>Who are the {number(data.people)} people?</h2><p class="soft small">Everyone who used it in the last {days} days</p></header>
          <Bars total={data.people} rows={[{ name: 'Already used it before', people: data.life.known }, { name: 'New', people: data.life.fresh }, { name: 'Came back after a long break', people: data.life.back }]} />
          {#if data.life.quiet}<footer>{number(data.life.quiet)} more {data.life.quiet === 1 ? 'person' : 'people'} used it in the {days} days before, but not since.</footer>{/if}</section>
        <section class="card"><header><h2>Do new people come back?</h2><p class="soft small">24% means: of 100 new people, 24 were there again on that day</p></header>
          <Heat cols={BACK} rows={parts.map((p: Part) => ({ name: app ? PLATFORM[p.platform as Platform] : nameOf(p.app), values: p.sum.back, part: p }))}>{#snippet name(r)}{#if app}<Plat on={r.part.platform as Platform} />{:else}<AppTag app={find(r.part.app)} />{/if}{/snippet}</Heat></section>
      </div>
      <section class="card"><details class="more"><summary>Is it getting better? Week by week</summary>
        <p class="soft small">Each row is the people who were new in that week. Higher numbers further down mean that newer people come back more often.</p>
        {#if data.weeks.length}<Heat cols={BACK} rows={data.weeks.map(w => ({ name: `Week of ${dayName(w.week).slice(4)}`, values: w.back, people: w.people }))}>{#snippet name(r)}{r.name}<small class="dev">{number(r.people)} new</small>{/snippet}</Heat>{:else}<p class="soft">Nobody was new in the last 8 weeks.</p>{/if}</details></section>
    {:else if tab === 'funnels'}
      {#each used.filter(a => actions(a.id).length > 1) as a (a.id)}<Funnel app={a} names={actions(a.id).map(x => x.name)} {days} {platform} titled={!app} />
      {:else}<Blank icon="reports" title="Too little to compare" text="This needs an app in which people do at least two different things." />{/each}
    {:else if tab === 'versions'}
      <div class={app ? 'stack' : 'two'}>{#each used as a (a.id)}
        <section class="card"><header><h2>{#if app}Which version do people have?{:else}<AppTag app={a} />{/if}</h2><p class="soft small">The one they used last</p></header>
          {#each groups.filter(g => g.app === a.id) as g (g.platform)}{@const k = `${g.app} ${g.platform}`}<div class="stack tight"><h3><Plat on={g.platform} /></h3>
            <Bars total={g.people} rows={g.versions.slice(0, open[k] ? undefined : 4).map(v => ({ name: v.version || 'Not known', note: v.version && v.version === g.last ? 'Newest' : '', people: v.people }))} />
            {@render more(k, g.versions.length, 4)}</div>{:else}<p class="soft">This app did not send its version.</p>{/each}</section>{/each}</div>
      <p class="soft small">“Newest” is the newest version that somebody uses. Not everyone updates at once, so a control can hold back something new from old versions.</p>
    {:else}
      <div class={app ? 'stack' : 'two'}>{#each used as a (a.id)}
        <section class="card"><header><h2>{#if app}How long do people stay?{:else}<AppTag app={a} />{/if}</h2><p class="soft small">On a day they use it. The dot is typical: half stay shorter, half longer</p></header>
          <Load path="/reports?days={days}&app={a.id}{platform ? `&platform=${platform}` : ''}" small>{#snippet children(o: Overview | null)}<Stay parts={o?.platforms ?? []} />{/snippet}</Load></section>{/each}</div>
      <section class="card"><details class="more"><summary>How is this counted?</summary><p class="soft small">Time is counted between things people do. A break of more than 5 minutes is left out, and so is the time after the last thing, so the real time is rather longer. The bar ends where 9 of 10 people have stopped.</p></details></section>
    {/if}
  </div>
{/if}
