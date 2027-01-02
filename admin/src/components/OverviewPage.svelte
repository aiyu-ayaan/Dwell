<script lang="ts" module>
  /** Keeps the last seen numbers ready when switching back, while fresh numbers load in parallel. */
  const seen = new Map<string, unknown>();
</script>

<script lang="ts">
  import { untrack } from 'svelte';
  import { api, Failed, message, type App, type Devices, type Feedback, type Metric, type Overview, type Part, type Platform } from '../lib/api';
  import { live } from '../lib/live.svelte';
  import { change, duration, number, PLATFORM, sayEvent, when } from '../lib/words';
  import type { Context } from './Shell.svelte';
  import AppTag from './AppTag.svelte';
  import Counted from './Counted.svelte';
  import Blank from './Blank.svelte';
  import Chart, { type Line } from './Chart.svelte';
  import Delta from './Delta.svelte';
  import Heat from './Heat.svelte';
  import Icon from './Icon.svelte';
  import Icons from './Icons.svelte';
  import Overlap from './Overlap.svelte';
  import Plat from './Plat.svelte';
  import Ratings from './Ratings.svelte';
  import Stay from './Stay.svelte';

  let { apps, app, dev, owner, days, platform, platforms, sent, query, to }: Context = $props();

  const METRICS: { id: Metric; name: string; help: string }[] = [
    { id: 'people', name: 'People', help: 'Who used it at least once that day.' },
    { id: 'fresh', name: 'New people', help: 'Who opened it for the first time.' },
    { id: 'visits', name: 'Visits', help: 'How many times it was used. One person can visit often.' },
    { id: 'time', name: 'Typical time', help: 'Half of the people stay longer that day, half shorter.' },
  ];

  const reportPath = $derived(`/reports?${query}`);
  const devicesPath = $derived(`/reports/devices?${query}`);
  const feedbackPath = $derived(`/feedback${app ? `?app=${app.id}` : dev ? '?dev=true' : ''}`);

  let reportState = $state.raw<{ key: string; value: Overview | null } | undefined>();
  let devicesState = $state.raw<{ key: string; value: Devices } | undefined>();
  let feedbackState = $state.raw<{ key: string; value: Feedback[] } | undefined>();
  let error = $state('');
  let staleError = $state('');
  let devicesError = $state('');
  let feedbackError = $state('');
  let busy = $state(false);
  let latest = 0;
  let lastLoadedAt = 0;

  let metric = $state<Metric>('people');
  let by = $state<'app' | 'platform'>('app');
  let held = $state.raw<Overview>();
  let tabs = $state<HTMLElement>();

  const data = $derived(reportState?.value ?? null);
  const devices = $derived(devicesState?.key === devicesPath ? devicesState.value : undefined);
  const feedback = $derived(feedbackState?.key === feedbackPath ? feedbackState.value : undefined);
  const now = $derived(held ?? data);
  const shown = $derived(METRICS.find(m => m.id === metric)!);
  const several = $derived(!app && apps.length > 1);
  const find = (id: number) => apps.find(a => a.id === id);
  const say = (m: Metric, n: number) => m === 'time' ? duration(n) : number(n);
  // Minutes give the scale of the chart round steps.
  const values = (p: Part) => metric === 'time' ? p.days.time.map(s => s / 60) : p.days[metric];

  async function load() {
    const mine = ++latest;
    const rPath = reportPath, dPath = devicesPath, fPath = feedbackPath;
    busy = reportState?.key !== rPath;
    const [rRes, dRes, fRes] = await Promise.allSettled([
      api<Overview | null>('GET', rPath),
      api<Devices>('GET', dPath),
      api<Feedback[]>('GET', fPath),
    ]);
    if (mine !== latest) return;

    for (const res of [rRes, dRes, fRes]) {
      if (res.status === 'rejected' && res.reason instanceof Failed && res.reason.status === 401) {
        location.replace('/sign-in/');
        return;
      }
    }

    if (rRes.status === 'fulfilled') {
      reportState = { key: rPath, value: rRes.value };
      error = '';
      staleError = '';
      lastLoadedAt = Date.now();
      if (seen.size > 60) seen.clear();
      seen.set(rPath, rRes.value);
      live.at = new Date().toLocaleTimeString('en-GB', { hour: '2-digit', minute: '2-digit' });
      live.off = false;
    } else {
      const msg = message(rRes.reason);
      if (reportState?.key !== rPath) { reportState = undefined; error = msg; }
      else { staleError = msg; live.off = true; }
    }

    if (dRes.status === 'fulfilled') {
      devicesState = { key: dPath, value: dRes.value };
      devicesError = '';
      seen.set(dPath, dRes.value);
    } else if (devicesState?.key !== dPath) {
      devicesState = undefined;
      devicesError = message(dRes.reason);
    }

    if (fRes.status === 'fulfilled') {
      feedbackState = { key: fPath, value: fRes.value };
      feedbackError = '';
      seen.set(fPath, fRes.value);
    } else if (feedbackState?.key !== fPath) {
      feedbackState = undefined;
      feedbackError = message(fRes.reason);
    }

    busy = false;
  }

  async function retryDevices() {
    const dPath = devicesPath;
    devicesError = '';
    try {
      const value = await api<Devices>('GET', dPath);
      if (dPath !== devicesPath) return;
      devicesState = { key: dPath, value };
      seen.set(dPath, value);
    } catch (e) {
      if (e instanceof Failed && e.status === 401) return location.replace('/sign-in/');
      devicesError = message(e);
    }
  }

  async function retryFeedback() {
    const fPath = feedbackPath;
    feedbackError = '';
    try {
      const value = await api<Feedback[]>('GET', fPath);
      if (fPath !== feedbackPath) return;
      feedbackState = { key: fPath, value };
      seen.set(fPath, value);
    } catch (e) {
      if (e instanceof Failed && e.status === 401) return location.replace('/sign-in/');
      feedbackError = message(e);
    }
  }

  $effect(() => {
    const rPath = reportPath, dPath = devicesPath, fPath = feedbackPath;
    untrack(() => {
      held = undefined;
      if (seen.has(rPath)) reportState = { key: rPath, value: seen.get(rPath) as Overview | null };
      if (seen.has(dPath)) devicesState = { key: dPath, value: seen.get(dPath) as Devices };
      if (seen.has(fPath)) feedbackState = { key: fPath, value: seen.get(fPath) as Feedback[] };
      load();
    });

    const intervalMs = 30_000;
    let timer: ReturnType<typeof setInterval> | undefined;
    const start = () => {
      if (timer || document.hidden) return;
      timer = setInterval(() => { if (!document.hidden) load(); }, intervalMs);
    };
    const stop = () => {
      if (!timer) return;
      clearInterval(timer);
      timer = undefined;
    };
    const onVisibility = () => {
      if (document.hidden) stop();
      else {
        if (Date.now() - lastLoadedAt >= intervalMs) load();
        start();
      }
    };

    start();
    document.addEventListener('visibilitychange', onVisibility);
    return () => {
      latest++;
      stop();
      document.removeEventListener('visibilitychange', onVisibility);
    };
  });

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
    ...(several ? data.apps.filter(p => p.sum.people).slice(0, 6).map(p => ({ name: find(p.app)!.name, values: p.sum.back, part: p })) : data.platforms.length > 1 ? data.platforms.map(p => ({ name: PLATFORM[p.platform as Platform], values: p.sum.back_same, part: p })) : [])] : []);
  const nobody = $derived(!data || !data.all.sum.people && !data.all.sum.before.people);
  const appRows = $derived(
    apps
      .map(a => ({ app: a, sum: data?.apps.find(p => p.app === a.id)?.sum }))
      .sort((a, b) => (b.sum?.people ?? 0) - (a.sum?.people ?? 0))
  );
  const recentFeedback = $derived((feedback ?? []).filter(f => !platform || f.platform === platform).slice(0, 3));

  function key(e: KeyboardEvent) {
    let i = METRICS.findIndex(m => m.id === metric);
    if (e.key === 'ArrowLeft') i = (i - 1 + METRICS.length) % METRICS.length;
    else if (e.key === 'ArrowRight') i = (i + 1) % METRICS.length;
    else if (e.key === 'Home') i = 0;
    else if (e.key === 'End') i = METRICS.length - 1;
    else return;
    e.preventDefault();
    metric = METRICS[i].id;
    (tabs?.children[i] as HTMLElement | undefined)?.focus();
  }
</script>

{#if reportState}
  <div class={['stack', busy && 'busy']} aria-busy={busy}>
    {#if staleError}
      <div class="notice" role="status">
        <Icon name="warn" />
        <p>Showing earlier numbers. {staleError}</p>
        <button type="button" class="button" onclick={load}>Try again</button>
      </div>
    {/if}
    {#if !data || !apps.length}
      <Blank icon="apps" title="Add your first app" text={owner ? 'Then a developer connects it, and you see people here a few seconds after somebody opens it.' : 'An owner has to add an app, or give you access to one.'}>{#if owner}<a class="button main" href="/add/">Add app</a>{/if}</Blank>
    {:else if nobody && app}
      {#if app.connected.length}<Blank icon="overview" title="Nobody in these days" text="Nobody used {app.name}{platform ? ` on ${PLATFORM[platform]}` : ''} in the last {days} days. Choose more days at the top." />
      {:else}<Blank icon="apps" title="{app.name} has no data yet" text="Ask your developer to connect the app, then open it once. It appears here a few seconds later."><a class="button main" href="/add/?connect={app.id}">Connect it</a></Blank>{/if}
    {:else}
      {#if !nobody}
        <p class="say">{number(data.all.sum.people)} {data.all.sum.people === 1 ? 'person' : 'people'} used {app?.name ?? 'your apps'}{platform ? ` on ${PLATFORM[platform]}` : ''} in the last {days} days{#if more !== null}, {more === 0 ? 'the same as' : `${number(Math.abs(more))}% ${more < 0 ? 'fewer' : 'more'} than`} in the {days} days before{/if}.</p>
        <section class="card now" aria-labelledby="now">
          <div class="now-head">
            <div class="now-title">
              <h2 id="now">Right now</h2>
              <span class={['now-state', held && 'paused']} role="status">
                <i class="now-dot" aria-hidden="true"></i>{held ? 'Paused' : 'Live'}
              </span>
            </div>
            <p><b>{number(now!.now)}</b> <span class="soft">{now!.now === 1 ? 'person' : 'people'} in the last 5 minutes</span></p>
            {#if sent}<p class="soft small">Everyone, not only the people chosen above.</p>{/if}
          </div>
          <ul>{#each now!.recent.slice(0, 3) as r, i (i)}<li><Icon name={r.platform} /><span class="sr">{PLATFORM[r.platform]}: </span><span><strong>{sayEvent(r.name, find(r.app))}</strong>{#if !app}<span class="soft">{` in ${find(r.app)?.name}`}</span>{/if}</span><time class="soft small" datetime={new Date(r.at).toISOString()}>{new Date(r.at).toLocaleTimeString('en-GB')}</time></li>{:else}<li class="soft">Nothing in the last 24 hours</li>{/each}</ul>
          <button type="button" class="button" aria-pressed={!!held} onclick={() => (held = held ? undefined : data)}>{held ? 'Continue' : 'Pause'}</button>
          <div class="now-counted"><Counted of={['now']} /></div>
        </section>
        <section class="card flush" aria-label="Key numbers">
          <div class="kpis" role="tablist" aria-label="Number shown in the chart" bind:this={tabs}>
            {#each METRICS as m (m.id)}<button type="button" role="tab" aria-selected={m.id === metric} aria-controls="chart" tabindex={m.id === metric ? 0 : -1} onclick={() => (metric = m.id)} onkeydown={key}><span>{m.name}</span><strong>{say(m.id, data.all.sum[m.id])}</strong><Delta value={change(data.all.sum[m.id], data.all.sum.before[m.id])} /></button>{/each}
          </div>
          <div class="in" id="chart" role="tabpanel" aria-label={shown.name}>
            <Chart {lines} days={data.days} label={shown.name} help={shown.help} show={metric === 'time' ? m => duration(m * 60) : number} least={metric === 'time' ? 2 : 4}>
              {#snippet side()}{#if several && !platform}<div class="pick" role="group" aria-label="Lines in the chart"><button type="button" aria-pressed={by === 'app'} onclick={() => (by = 'app')}>By app</button><button type="button" aria-pressed={by === 'platform'} onclick={() => (by = 'platform')}>By device</button></div>{/if}{/snippet}
            </Chart></div>
          <footer>{several ? 'Someone who uses two apps counts once in “Everyone”, but only when both apps know it is the same person. ' : ''}The dashed end is today.<Counted of={['people', 'fresh', 'visits', 'time', 'change']} /></footer>
        </section>
      {/if}
      {#if !app}
        <section class="card"><header class="line"><div><h2>Apps</h2><p class="soft small">Each app on its own</p></div>{#if owner}<a class="button" href="/add/"><Icon name="plus" />Add app</a>{/if}</header>
          <div class="scroll"><table><thead><tr><th scope="col">App</th><th scope="col">Used on</th><th scope="col" class="r">People</th><th scope="col" class="r">Change</th><th scope="col" class="r">New people</th><th scope="col" class="r">Visits</th><th scope="col" class="r">Back after 30 days</th><th scope="col" class="r">Typical time</th></tr></thead>
            <tbody>{#each appRows as { app: a, sum: s } (a.id)}
              <tr><td><a href={to('/', a.id)}><AppTag app={a} /></a></td><td><Icons on={a.platforms} /></td>
                {#if !a.connected.length && a.people !== null}<td colspan="6" class="soft">Not connected yet{#if owner}. <a href="/add/?connect={a.id}">Connect it</a>{/if}</td>
                {:else if platform && !a.platforms.includes(platform)}<td colspan="6" class="soft">Not on {PLATFORM[platform]}</td>
                {:else if s}<td class="r"><strong>{number(s.people)}</strong></td><td class="r"><Delta value={change(s.people, s.before.people)} /></td><td class="r">{number(s.fresh)}</td><td class="r">{number(s.visits)}</td><td class="r">{s.back[2] === null ? 'Not yet' : `${s.back[2]}%`}</td><td class="r">{duration(s.time)}</td>{/if}</tr>{/each}</tbody></table></div><Counted of={['people', 'change', 'fresh', 'visits', 'back', 'time']} /></section>
      {/if}
      {#if !nobody}
        <div class="row32">
          <section class="card"><header><h2>{several ? 'Do people use more than one app?' : 'Where do people use it?'}</h2><p class="soft small">Each person is in one row only</p></header>
            {#if devices}
              <Overlap paths={several ? devices.apps : devices.platforms} kinds={several ? apps.filter(a => devices.apps.some(p => p.path.includes(String(a.id)))) : platforms.filter(p => !platform || p === platform)} />
            {:else if devicesError}
              <div class="notice bad" role="alert"><Icon name="warn" /><p>{devicesError}</p><button type="button" class="button" onclick={retryDevices}>Try again</button></div>
            {:else}
              <div class="skeleton-inline" role="status" aria-label="Loading"><span class="sr">Loading</span><span class="skel-bar skel-w-lg" aria-hidden="true"></span><span class="skel-bar skel-w-md" aria-hidden="true"></span></div>
            {/if}
            <footer>Dwell knows it is the same person only when the app says so. Otherwise somebody with two devices is two people here.</footer><Counted of={['people', 'mix']} /></section>
          <section class="card"><header><h2>Do new people come back?</h2><p class="soft small">Out of 100 new people, how many were there again on that day</p></header>
            <Heat cols={['After 1 day', '7 days', '30 days']} rows={back}>{#snippet name(r)}{#if r.part?.app}<AppTag app={find(r.part.app)} />{:else if r.part?.platform}<Plat on={r.part.platform} />{:else}{r.name}{/if}{/snippet}</Heat>
            <footer>{!several && back.length > 1 ? '“Anywhere” is people who came back on any device. The other rows are people who started there and came back there. ' : ''}“Not yet”: nobody could have come back after so many days.</footer><Counted of={!several && back.length > 1 ? ['fresh', 'back', 'same'] : ['fresh', 'back']} /></section>
        </div>
        <div class="two">
          <section class="card"><header><h2>How long do people stay?</h2><p class="soft small">Typical time on a day they use it</p></header><Stay parts={data.platforms} /><Counted of={['time', 'most', 'average']} /></section>
          <section class="card"><header class="line"><h2>Latest feedback</h2><a class="link" href={to('/feedback/')}>View all</a></header>
            {#if sent}<p class="soft small">From everyone, not only from the people chosen above.</p>{/if}
            <Ratings {apps} {app} {dev} {platform} brief />
            {#if feedback}
              {#if recentFeedback.length}<ul class="rows">{#each recentFeedback as f (f.app + f.id)}<li><p>{f.message || `Rated ${f.score} of 5`}</p><div class="meta">{#if !app}<AppTag app={find(f.app)} />{/if}<Plat on={f.platform} text="{PLATFORM[f.platform]} {f.version}" /><span>{when(f.at)}</span></div></li>{/each}</ul>{:else}<p class="soft">Nothing new.</p>{/if}
            {:else if feedbackError}
              <div class="notice bad" role="alert"><Icon name="warn" /><p>{feedbackError}</p><button type="button" class="button" onclick={retryFeedback}>Try again</button></div>
            {:else}
              <div class="skeleton-inline" role="status" aria-label="Loading"><span class="sr">Loading</span><span class="skel-bar skel-w-lg" aria-hidden="true"></span><span class="skel-bar skel-w-md" aria-hidden="true"></span></div>
            {/if}
          </section>
        </div>
      {/if}
    {/if}
  </div>
{:else if error}
  <Blank icon="warn" title="This did not load" text="{error} Nothing is lost, Dwell keeps saving what people do.">
    <button type="button" class="button main" onclick={load}>Try again</button>
  </Blank>
{:else}
  <div class="skeleton" role="status" aria-label="Loading">
    <span class="sr">Loading</span>
    <div class="skel-card skel-hero" aria-hidden="true">
      <div class="skel-kpis">
        <span class="skel-bar skel-w-sm"></span>
        <span class="skel-bar skel-w-sm"></span>
        <span class="skel-bar skel-w-sm"></span>
        <span class="skel-bar skel-w-sm"></span>
      </div>
      <div class="skel-chart"></div>
    </div>
    <div class="skel-card" aria-hidden="true">
      <span class="skel-bar skel-w-md"></span>
      <span class="skel-bar skel-w-full"></span>
      <span class="skel-bar skel-w-lg"></span>
      <span class="skel-bar skel-w-md"></span>
    </div>
    <div class="skel-card" aria-hidden="true">
      <span class="skel-bar skel-w-md"></span>
      <span class="skel-bar skel-w-full"></span>
      <span class="skel-bar skel-w-lg"></span>
      <span class="skel-bar skel-w-md"></span>
    </div>
  </div>
{/if}

<style>
  .now-counted { grid-column: 1 / -1; }
  .now-head { display: grid; gap: var(--s1); }
  .now-title { display: flex; align-items: center; gap: var(--s2); }
  .now-state {
    display: inline-flex;
    align-items: center;
    gap: .375rem;
    padding: .125rem .5rem;
    border-radius: 999px;
    background: var(--status-bg);
    border: 1px solid var(--status-border);
    color: var(--soft);
    font-size: .75rem;
    font-weight: var(--label);
    line-height: 1.3;
  }
  .now-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--good);
    flex: none;
  }
  .now-state.paused {
    color: var(--warn);
    background: var(--warn-panel);
    border-color: var(--warn-line);
  }
  .now-state.paused .now-dot {
    background: var(--warn);
  }
</style>
