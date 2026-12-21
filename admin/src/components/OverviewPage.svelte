<script lang="ts">
  import type { App, Devices, Feedback, Metric, Overview, Part, Platform } from '../lib/api';
  import { change, duration, number, PLATFORM, sayEvent, when } from '../lib/words';
  import type { Context } from './Shell.svelte';
  import AppTag from './AppTag.svelte';
  import Blank from './Blank.svelte';
  import Chart, { type Line } from './Chart.svelte';
  import Delta from './Delta.svelte';
  import Heat from './Heat.svelte';
  import Icon from './Icon.svelte';
  import Icons from './Icons.svelte';
  import Load from './Load.svelte';
  import Overlap from './Overlap.svelte';
  import Plat from './Plat.svelte';
  import Stay from './Stay.svelte';
  let { data, apps, app, owner, days, platform, platforms, query, to }: Context & { data: Overview | null } = $props();
  const METRICS: { id: Metric; name: string; help: string }[] = [
    { id: 'people', name: 'People', help: 'Who used it at least once that day.' }, { id: 'fresh', name: 'New people', help: 'Who opened it for the first time.' },
    { id: 'visits', name: 'Visits', help: 'How many times it was used. One person can visit often.' }, { id: 'time', name: 'Typical time', help: 'Half of the people stay longer that day, half shorter.' },
  ];
  let metric = $state<Metric>('people'), by = $state<'app' | 'platform'>('app'), held = $state.raw<Overview>(), tabs = $state<HTMLElement>();
  const now = $derived(held ?? data), shown = $derived(METRICS.find(m => m.id === metric)!), several = $derived(!app && apps.length > 1);
  const find = (id: number) => apps.find(a => a.id === id);
  const say = (m: Metric, n: number) => m === 'time' ? duration(n) : number(n);
  // Minutes give the scale of the chart round steps.
  const values = (p: Part) => metric === 'time' ? p.days.time.map(s => s / 60) : p.days[metric];
  const lines = $derived.by((): Line[] => {
    if (!data) return [];
    const all: Line = { name: platform ? PLATFORM[platform] : 'Everyone', color: platform ? `var(--${platform})` : 'var(--ink)', icon: platform, values: values(data.all) };
    const parts: Line[] = several && by === 'app'
      ? data.apps.filter(p => p.sum.people).sort((a, b) => find(a.app)!.tone - find(b.app)!.tone || b.sum.people - a.sum.people).filter((p, i, list) => list.findIndex(q => find(q.app)!.tone === find(p.app)!.tone) === i).map(p => ({ name: find(p.app)!.name, color: `var(--app${find(p.app)!.tone})`, values: values(p) }))
      : platform || data.platforms.length < 2 ? [] : data.platforms.map(p => ({ name: PLATFORM[p.platform as Platform], color: `var(--${p.platform})`, icon: p.platform as Platform, values: values(p) }));
    return [all, ...(parts.length > 1 ? parts : [])];
  });
  const more = $derived(data ? change(data.all.sum.people, data.all.sum.before.people) : null);
  const back = $derived(data ? [{ name: several ? 'Any app' : app?.platforms.length === 1 || platform ? 'Everyone' : 'Anywhere', values: data.all.sum.back, part: undefined as Part | undefined },
    ...(several ? data.apps.filter(p => p.sum.people).slice(0, 6).map(p => ({ name: find(p.app)!.name, values: p.sum.back, part: p })) : data.platforms.length > 1 ? data.platforms.map(p => ({ name: PLATFORM[p.platform as Platform], values: p.sum.back, part: p })) : [])] : []);
  const nobody = $derived(!data || !data.all.sum.people && !data.all.sum.before.people);
  function key(e: KeyboardEvent) {
    const d = { ArrowLeft: -1, ArrowRight: 1 }[e.key]; if (!d) return;
    e.preventDefault(); const i = (METRICS.findIndex(m => m.id === metric) + d + 4) % 4; metric = METRICS[i].id; (tabs?.children[i] as HTMLElement).focus();
  }
  const table = (list: App[]) => [...list].sort((a, b) => (part(b)?.sum.people ?? 0) - (part(a)?.sum.people ?? 0));
  const part = (a: App) => data?.apps.find(p => p.app === a.id);
</script>

{#if !data || !apps.length}
  <Blank icon="apps" title="Add your first app" text={owner ? 'Then a developer connects it, and you see people here a few seconds after somebody opens it.' : 'An owner has to add an app, or give you access to one.'}>{#if owner}<a class="button main" href="/add/">Add app</a>{/if}</Blank>
{:else if nobody && app}
  {#if app.connected.length}<Blank icon="overview" title="Nobody in these days" text="Nobody used {app.name}{platform ? ` on ${PLATFORM[platform]}` : ''} in the last {days} days. Choose more days at the top." />
  {:else}<Blank icon="apps" title="{app.name} has no data yet" text="Ask your developer to connect the app, then open it once. It appears here a few seconds later."><a class="button main" href="/add/?connect={app.id}">Connect it</a></Blank>{/if}
{:else}
  {#if !nobody}
    <p class="say">{number(data.all.sum.people)} {data.all.sum.people === 1 ? 'person' : 'people'} used {app?.name ?? 'your apps'}{platform ? ` on ${PLATFORM[platform]}` : ''} in the last {days} days{#if more !== null}, {more === 0 ? 'the same as' : `${number(Math.abs(more))}% ${more < 0 ? 'fewer' : 'more'} than`} in the {days} days before{/if}.</p>
    <section class="card now" aria-labelledby="now"><div><h2 id="now">Right now</h2><p><b>{number(now!.now)}</b> <span class="soft">{now!.now === 1 ? 'person' : 'people'} in the last 5 minutes</span></p></div>
      <ul>{#each now!.recent.slice(0, 3) as r, i (i)}<li><Icon name={r.platform} /><span class="sr">{PLATFORM[r.platform]}: </span><span><strong>{sayEvent(r.name)}</strong>{#if !app}<span class="soft">{` in ${find(r.app)?.name}`}</span>{/if}</span><time class="soft small" datetime={new Date(r.at).toISOString()}>{new Date(r.at).toLocaleTimeString('en-GB')}</time></li>{:else}<li class="soft">Nothing in the last 24 hours</li>{/each}</ul>
      <button class="button" aria-pressed={!!held} onclick={() => (held = held ? undefined : data!)}>{held ? 'Continue' : 'Pause'}</button></section>
    <section class="card flush" aria-label="Key numbers">
      <div class="kpis" role="tablist" aria-label="Number shown in the chart" bind:this={tabs}>
        {#each METRICS as m (m.id)}<button role="tab" aria-selected={m.id === metric} aria-controls="chart" tabindex={m.id === metric ? 0 : -1} onclick={() => (metric = m.id)} onkeydown={key}><span>{m.name}</span><strong>{say(m.id, data.all.sum[m.id])}</strong><Delta value={change(data.all.sum[m.id], data.all.sum.before[m.id])} /></button>{/each}
      </div>
      <div class="in" id="chart" role="tabpanel" aria-label={shown.name}>
        <Chart {lines} days={data.days} label={shown.name} help={shown.help} show={metric === 'time' ? m => duration(m * 60) : number} least={metric === 'time' ? 2 : 4}>
          {#snippet side()}{#if several && !platform}<div class="pick" role="group" aria-label="Lines in the chart"><button aria-pressed={by === 'app'} onclick={() => (by = 'app')}>By app</button><button aria-pressed={by === 'platform'} onclick={() => (by = 'platform')}>By device</button></div>{/if}{/snippet}
        </Chart></div>
      <footer>{metric === 'time' ? 'Time is counted between things people do, so it is rather too low. Breaks of more than 5 minutes are left out. ' : ''}{several ? 'Someone who uses two apps counts once in “Everyone”, but only when both apps know it is the same person. ' : ''}The dashed end is today.</footer>
    </section>
  {/if}
  {#if !app}
    <section class="card"><header class="line"><div><h2>Apps</h2><p class="soft small">Each app on its own</p></div>{#if owner}<a class="button" href="/add/"><Icon name="plus" />Add app</a>{/if}</header>
      <div class="scroll"><table><thead><tr><th>App</th><th>Used on</th><th class="r">People</th><th class="r">Change</th><th class="r">New people</th><th class="r">Visits</th><th class="r">Back after 30 days</th><th class="r">Typical time</th></tr></thead>
        <tbody>{#each table(apps) as a (a.id)}{@const s = part(a)?.sum}
          <tr><td><a href={to('/', a.id)}><AppTag app={a} /></a></td><td><Icons on={a.platforms} /></td>
            {#if !a.connected.length && a.people !== null}<td colspan="6" class="soft">Not connected yet{#if owner}. <a href="/add/?connect={a.id}">Connect it</a>{/if}</td>
            {:else if platform && !a.platforms.includes(platform)}<td colspan="6" class="soft">Not on {PLATFORM[platform]}</td>
            {:else if s}<td class="r"><strong>{number(s.people)}</strong></td><td class="r"><Delta value={change(s.people, s.before.people)} /></td><td class="r">{number(s.fresh)}</td><td class="r">{number(s.visits)}</td><td class="r">{s.back[2] === null ? 'Not yet' : `${s.back[2]}%`}</td><td class="r">{duration(s.time)}</td>{/if}</tr>{/each}</tbody></table></div></section>
  {/if}
  {#if !nobody}
    <div class="row32">
      <section class="card"><header><h2>{several ? 'Do people use more than one app?' : 'Where do people use it?'}</h2><p class="soft small">Each person is in one row only</p></header>
        <Load path="/reports/devices?{query}" small>{#snippet children(d: Devices)}<Overlap paths={several ? d.apps : d.platforms} kinds={several ? apps.filter(a => d.apps.some(p => p.path.includes(String(a.id)))) : platforms.filter(p => !platform || p === platform)} />{/snippet}</Load>
        <footer>Dwell knows it is the same person only when the app says so. Otherwise somebody with two devices is two people here.</footer></section>
      <section class="card"><header><h2>Do new people come back?</h2><p class="soft small">Out of 100 new people, how many were there again on that day</p></header>
        <Heat cols={['After 1 day', '7 days', '30 days']} rows={back}>{#snippet name(r)}{#if r.part?.app}<AppTag app={find(r.part.app)} />{:else if r.part?.platform}<Plat on={r.part.platform} />{:else}{r.name}{/if}{/snippet}</Heat>
        <footer>“Not yet”: nobody could have come back after so many days.</footer></section>
    </div>
    <div class="two">
      <section class="card"><header><h2>How long do people stay?</h2><p class="soft small">Typical time on a day they use it</p></header><Stay parts={data.platforms} /></section>
      <section class="card"><header class="line"><h2>Latest feedback</h2><a class="link" href={to('/feedback/')}>View all</a></header>
        <Load path="/feedback{app ? `?app=${app.id}` : ''}" small>{#snippet children(list: Feedback[])}{@const some = list.filter(f => !platform || f.platform === platform).slice(0, 3)}
          {#if some.length}<ul class="rows">{#each some as f (f.app + f.id)}<li><p>{f.message || `Rated ${f.score} of 5`}</p><div class="meta">{#if !app}<AppTag app={find(f.app)} />{/if}<Plat on={f.platform} text="{PLATFORM[f.platform]} {f.version}" /><span>{when(f.at)}</span></div></li>{/each}</ul>{:else}<p class="soft">Nothing new.</p>{/if}{/snippet}</Load></section>
    </div>
  {/if}
{/if}
