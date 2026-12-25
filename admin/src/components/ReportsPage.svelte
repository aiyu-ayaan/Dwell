<!-- The dashboard of one app: each card is a question with its answer. “See more” shows how the answer comes about. -->
<script lang="ts" module>
  /** Keeps the last seen numbers ready when switching back, while fresh numbers load in parallel. */
  const seen = new Map<string, unknown>();
</script>

<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { api, Failed, message, type App, type EventNames, type Field, type Overview, type Part, type Platform, type Usage } from '../lib/api';
  import { csv, download } from '../lib/csv';
  import { live } from '../lib/live.svelte';
  import { change, dayName, duration, FIELD_KIND, nameField, newest, number, outOf, PLATFORM, sayEvent } from '../lib/words';
  import type { Context } from './Shell.svelte';
  import Actions from './Actions.svelte';
  import Bars from './Bars.svelte';
  import Counted from './Counted.svelte';
  import Blank from './Blank.svelte';
  import Chart, { type Line } from './Chart.svelte';
  import Delta from './Delta.svelte';
  import EventList from './EventList.svelte';
  import FieldEditor from './FieldEditor.svelte';
  import FieldsView from './FieldsView.svelte';
  import Funnel from './Funnel.svelte';
  import Icon from './Icon.svelte';
  import Heat from './Heat.svelte';
  import Load from './Load.svelte';
  import Plat from './Plat.svelte';
  import Stay from './Stay.svelte';

  let { app, days, platform, query, to, reload }: Omit<Context, 'app'> & { app: App } = $props();

  const VIEWS = { events: 'What people do', fields: 'Custom fields', retention: 'Do people come back?', funnels: 'Where do people stop?', versions: 'Do people update?', time: 'How long do people stay?' };
  type View = keyof typeof VIEWS;
  const BACK = ['After 1 day', '7 days', '30 days'];

  const usagePath = $derived(`/reports/usage?${query}`);
  const overviewPath = $derived(`/reports?${query}`);
  const fieldsPath = $derived(`/apps/${app.id}/fields`);
  const namesPath = $derived(`/apps/${app.id}/events`);

  let reportState = $state.raw<{ key: string; usage: Usage | null; overview: Overview | null } | undefined>();
  let fieldsState = $state.raw<{ key: string; value: Field[] } | undefined>();
  let namesState = $state.raw<{ key: string; value: EventNames } | undefined>();
  let namesError = $state('');
  let error = $state('');
  let staleError = $state('');
  let fieldsError = $state('');
  let busy = $state(false);
  let latestReports = 0;
  let latestFields = 0;
  let lastLoadedAt = 0;

  let view = $state<View>();
  let open = $state<Record<string, boolean>>({});
  let editor = $state<FieldEditor>();
  let picked = $state<string>();

  const data = $derived(reportState?.usage ?? null);
  const all = $derived(reportState?.overview ?? null);
  const list = $derived(namesState?.key === namesPath ? namesState.value : undefined);
  const toCheck = $derived((list?.events.filter(e => e.missing).length ?? 0) + (list?.differ.length ?? 0));
  const fields = $derived(fieldsState?.key === fieldsPath ? fieldsState.value : []);

  async function loadReports() {
    const mine = ++latestReports;
    const uPath = usagePath, oPath = overviewPath, key = `${uPath}|${oPath}`;
    busy = reportState?.key !== key;
    try {
      const [usage, overview] = await Promise.all([
        api<Usage | null>('GET', uPath),
        api<Overview | null>('GET', oPath),
      ]);
      if (mine !== latestReports) return;
      reportState = { key, usage, overview };
      error = '';
      staleError = '';
      lastLoadedAt = Date.now();
      if (seen.size > 60) seen.clear();
      seen.set(key, { usage, overview });
      live.at = new Date().toLocaleTimeString('en-GB', { hour: '2-digit', minute: '2-digit' });
      live.off = false;
    } catch (e) {
      if (mine !== latestReports) return;
      if (e instanceof Failed && e.status === 401) return location.replace('/sign-in/');
      const msg = message(e);
      if (reportState?.key !== key) { reportState = undefined; error = msg; }
      else { staleError = msg; live.off = true; }
    }
    busy = false;
    // After the numbers, so that they never wait for it.
    if (mine === latestReports && namesState?.key !== namesPath) loadNames();
  }

  async function loadNames() {
    const path = namesPath;
    namesError = '';
    try {
      const value = await api<EventNames>('GET', path);
      if (path === namesPath) namesState = { key: path, value };
    } catch (e) { if (path === namesPath) namesError = message(e); }
  }

  async function loadFields() {
    const mine = ++latestFields;
    const fPath = fieldsPath;
    fieldsError = '';
    try {
      const value = await api<Field[]>('GET', fPath);
      if (mine !== latestFields) return;
      fieldsState = { key: fPath, value };
      seen.set(fPath, value);
    } catch (e) {
      if (mine !== latestFields) return;
      if (e instanceof Failed && e.status === 401) return location.replace('/sign-in/');
      fieldsError = message(e);
    }
  }

  // Live report data: parallel fetch + single 30s timer paused while tab is hidden.
  $effect(() => {
    const key = `${usagePath}|${overviewPath}`;
    untrack(() => {
      if (seen.has(key)) {
        const cached = seen.get(key) as { usage: Usage | null; overview: Overview | null };
        reportState = { key, usage: cached.usage, overview: cached.overview };
      }
      loadReports();
    });

    const intervalMs = 30_000;
    let timer: ReturnType<typeof setInterval> | undefined;
    const start = () => {
      if (timer || document.hidden) return;
      timer = setInterval(() => { if (!document.hidden) loadReports(); }, intervalMs);
    };
    const stop = () => {
      if (!timer) return;
      clearInterval(timer);
      timer = undefined;
    };
    const onVisibility = () => {
      if (document.hidden) stop();
      else {
        if (Date.now() - lastLoadedAt >= intervalMs) loadReports();
        start();
      }
    };

    start();
    document.addEventListener('visibilitychange', onVisibility);
    return () => {
      latestReports++;
      stop();
      document.removeEventListener('visibilitychange', onVisibility);
    };
  });

  // Static custom fields metadata: fetch once per app (and on manual reload), never poll every 30s.
  $effect(() => {
    const fPath = fieldsPath;
    untrack(() => {
      if (seen.has(fPath)) fieldsState = { key: fPath, value: seen.get(fPath) as Field[] };
      loadFields();
    });
    return () => { latestFields++; };
  });

  // The address holds what is open, so "back" in the browser works and it can be shared.
  function read() { const want = location.hash.slice(6); view = want in VIEWS ? want as View : undefined; }
  function go(e: MouseEvent, next?: View) { if (e.ctrlKey || e.metaKey || e.shiftKey) return; e.preventDefault(); e.stopPropagation(); if (next) location.hash = `view-${next}`; else history.pushState(history.state, '', to('/reports/')); view = next; scrollTo(0, 0); }
  onMount(() => { picked = new URLSearchParams(location.search).get('field') ?? undefined; read(); });

  const mayChange = $derived(app.role !== 'viewer');
  const sum = $derived(all?.all.sum);
  const back = $derived(sum?.back ?? []);
  const parts = $derived((all?.platforms ?? []).filter(p => p.sum.people));
  const names = $derived(data?.actions.map(a => a.name) ?? []);
  const event = (name: string) => to(`/reports/event/?${new URLSearchParams({ name })}`);
  const lines = $derived.by((): Line[] => !all ? [] : [{ name: platform ? PLATFORM[platform] : 'Everyone', color: platform ? `var(--${platform})` : 'var(--ink)', icon: platform, values: all.all.days.people },
    ...(!platform && parts.length > 1 ? parts.map(p => ({ name: PLATFORM[p.platform as Platform], color: `var(--${p.platform})`, icon: p.platform as Platform, values: p.days.people })) : [])]);
  const steps = $derived(names.slice(0, 3));
  const funnel = $derived(`/reports/funnel?${query}&${new URLSearchParams({ hours: '168', steps: JSON.stringify(steps) })}`);
  /** People are counted for each device, never together: somebody with two devices would count twice. */
  const groups = $derived.by(() => {
    const by = new Map<string, Usage['versions']>();
    for (const v of data?.versions ?? []) { const k = v.platform; by.set(k, [...by.get(k) ?? [], v]); }
    return [...by.values()].map(versions => { const last = newest(versions.map(v => v.version)); return { platform: versions[0].platform, last, versions, people: versions.reduce((n, v) => n + v.people, 0), fresh: versions.find(v => v.version === last)?.people ?? 0 }; });
  });

  function save() {
    if (!data) return;
    const sheets = {
      events: () => [['What they did', 'Name for developers', 'Used on', 'People', 'Times'], ...data.actions.map(a => [sayEvent(a.name, app), a.name, a.platforms.map(p => PLATFORM[p]).join(' '), a.people, a.times])],
      retention: () => [['Week', 'New people', ...BACK.map(b => `${b}, percent`)], ...data.weeks.map(w => [w.week, w.people, ...w.back])],
      versions: () => [['Used on', 'Version', 'People'], ...data.versions.map(v => [PLATFORM[v.platform], v.version, v.people])],
    };
    if (view && view in sheets) download(`dwell-${view}-${data.first}-to-${data.last}.csv`, csv(sheets[view as keyof typeof sheets]()));
  }
</script>

<svelte:window onhashchange={read} onpopstate={read} />
{#snippet more(id: View, text = 'See more')}<a class="link" href="#view-{id}" onclick={e => { if (id === 'fields') picked = undefined; go(e, id); }}>{text}<span class="sr">: {VIEWS[id]}</span></a>{/snippet}

{#if reportState}
  <div class={['stack', busy && 'busy']} aria-busy={busy}>
    {#if staleError}
      <div class="notice" role="status">
        <Icon name="warn" />
        <p>Showing earlier numbers. {staleError}</p>
        <button type="button" class="button" onclick={loadReports}>Try again</button>
      </div>
    {/if}

    {#if !data || !data.people && !data.life.quiet}
      <Blank icon="reports" title="Nothing here in these days" text="Once people use a connected app, you see here what they do. Choose more days, or all devices, at the top." />
    {:else if !view}
      <div class="dash">
        <section class="card wide">
          <header class="line"><h2>People</h2><p class="soft small">{number(data.normal_day)} on a normal day{days === 30 ? `, ${outOf(data.normal_day, data.people)} people` : ''}</p></header>
          <p class="answer"><strong>{number(data.people)}</strong> {data.people === 1 ? 'person' : 'people'} in {days} days {#if sum && sum.before.people >= 5}<Delta value={change(sum.people, sum.before.people)} />{/if}</p>
          {#if all}<Chart {lines} days={all.days} label="People" />{/if}
          <Counted of={['people', 'day', 'change']} />
        </section>

        <section class="card">
          <header class="line"><h2>What people do</h2>{@render more('events')}</header>
          <Bars total={data.people} rows={data.actions.slice(0, 8).map(a => ({ name: sayEvent(a.name, app), people: a.people, href: event(a.name) }))} />
          {#if toCheck}<p class="with small"><Icon name="warn" /><a href="#view-events" onclick={e => go(e, 'events')}>{toCheck} {toCheck === 1 ? 'thing' : 'things'} to check in the list of names</a></p>{/if}
          {#if data.lost}<p class="soft small">{number(data.lost)} {data.lost === 1 ? 'record' : 'records'} could not be kept on people’s devices, so the real numbers can be a little higher.</p>{/if}
          <Counted of={['did']} />
        </section>

        <section class="card">
          <header class="line"><h2>Custom fields</h2>{#if fields.length}{@render more('fields')}{/if}</header>
          {#if fieldsError}
            <div class="notice bad" role="alert"><Icon name="warn" /><p>{fieldsError}</p><button type="button" class="button" onclick={loadFields}>Try again</button></div>
          {:else if fields.length}
            <ul class="keys one">
              {#each fields.slice(0, 5) as f (f.key)}
                <li>
                  <a href="#view-fields" onclick={e => { picked = f.key; go(e, 'fields'); }}>
                    <span><strong>{nameField(f)}</strong>{#if f.name && f.name !== f.key}<small class="dev mono">{f.key}</small>{/if}</span>
                    <small>{f.kind ? FIELD_KIND[f.kind] : 'Nothing has arrived'}</small>
                  </a>
                </li>
              {/each}
            </ul>
          {:else}
            <p class="soft">Extra facts your app sends, such as the plan or the file format.</p>
          {/if}
          {#if mayChange}<div class="actions"><button type="button" class={['button', !fields.length && 'main']} onclick={() => editor?.write()}><Icon name="plus" />Add custom field</button></div>{/if}
        </section>

        <section class="card">
          <header class="line"><h2>Do people come back?</h2>{@render more('retention')}</header>
          {#if typeof back[1] === 'number'}<p class="answer"><strong>{back[1]} of 100</strong> new people are back after 7 days</p>{:else}<p class="answer"><strong>Too early</strong> Nobody has been new for 7 days yet</p>{/if}
          <dl class="defs tight">{#each BACK as b, i (b)}<div><dt>{b}</dt><dd>{typeof back[i] === 'number' ? `${back[i]}%` : 'Not yet'}</dd></div>{/each}</dl>
          <Counted of={['fresh', 'back']} />
        </section>

        <section class="card">
          <header class="line"><h2>Where do people stop?</h2>{#if steps.length > 1}{@render more('funnels', 'Choose steps')}{/if}</header>
          {#if steps.length > 1}
            <Load path={funnel} every={0} small>
              {#snippet children(n: number[])}
                {#if n[0]}<p class="answer"><strong>{outOf(n[n.length - 1], n[0])}</strong> do all {n.length} steps</p><Bars total={n[0]} rows={n.map((people, i) => ({ name: sayEvent(steps[i] ?? '', app), people }))} />{:else}<p class="soft">Nobody did the first step.</p>{/if}
              {/snippet}
            </Load>
            <Counted of={['funnel']} />
          {:else}
            <p class="soft">Needs at least two different things that people do.</p>
          {/if}
        </section>

        <section class="card">
          <header class="line"><h2>Do people update?</h2>{#if groups.length}{@render more('versions')}{/if}</header>
          {#if groups.length}<ul class="rows">{#each groups as g (g.platform)}<li class="line"><Plat on={g.platform} /><span><strong>{outOf(g.fresh, g.people)}</strong> <span class="soft">have {g.last || 'an unknown version'}</span></span></li>{/each}</ul><Counted of={['version']} />{:else}<p class="soft">This app does not send its version.</p>{/if}
        </section>

        <section class="card">
          <header class="line"><h2>How long do people stay?</h2>{@render more('time')}</header>
          <p class="answer"><strong>{duration(sum?.time ?? 0)}</strong> on a typical day</p>
          {#if parts.length > 1}<dl class="defs tight">{#each parts as p (p.platform)}<div><dt>{PLATFORM[p.platform as Platform]}</dt><dd>{duration(p.sum.time)}</dd></div>{/each}</dl>{/if}
          <Counted of={['time']} />
        </section>

        <section class="card">
          <header class="line"><h2>One person, several devices</h2><a class="link" href="/settings/app/?id={app.id}#sign-in">{app.signs_in ? 'Settings' : 'Set up'}</a></header>
          {#if app.signs_in}<p class="answer"><strong>{outOf(sum?.signed_in ?? 0, sum?.people ?? 0)}</strong> are signed in</p><p class="soft small">They count once on all their devices. Everybody else counts once for each device.</p>
            {#if parts.length > 1}<dl class="defs tight">{#each parts as p (p.platform)}<div><dt>{PLATFORM[p.platform as Platform]}</dt><dd>{outOf(p.sum.signed_in, p.sum.people)}</dd></div>{/each}</dl>{/if}
            <Counted of={['signed']} />
          {:else}<p class="answer"><strong>Off</strong></p><p class="soft small">Somebody who uses two devices counts as two people, so the numbers can be too high.</p>{/if}
        </section>
      </div>
      <FieldEditor bind:this={editor} list={fields} reload={async (_, key) => { await loadFields(); if (key) { picked = key; location.hash = 'view-fields'; view = 'fields'; scrollTo(0, 0); } }} {app} />
    {:else}
      <div class="stack">
        <div class="line">
          <div><a class="back" href={to('/reports/')} onclick={e => go(e)}><Icon name="back" />Dashboard</a><h2 class="big">{VIEWS[view]}</h2></div>
          {#if ['events', 'retention', 'versions'].includes(view)}<button type="button" class="button" onclick={save}>Download as a spreadsheet</button>{/if}
        </div>
        {#if view === 'events'}
          <section class="card" aria-label="What people do"><Actions {app} rows={data.actions} people={data.people} {platform} {to} /><Counted of={['did', 'times', 'change']} /></section>
          {#if namesError}
            <div class="notice bad" role="alert"><Icon name="warn" /><p>{namesError}</p><button type="button" class="button" onclick={loadNames}>Try again</button></div>
          {:else if list}
            <EventList {app} {list} changed={() => Promise.all([loadNames(), reload()])} />
          {/if}
        {:else if view === 'fields'}
          {#if fieldsError}
            <div class="notice bad" role="alert"><Icon name="warn" /><p>{fieldsError}</p><button type="button" class="button" onclick={loadFields}>Try again</button></div>
          {:else}
            <FieldsView list={fields} reload={loadFields} {app} {query} {to} first={picked} />
          {/if}
        {:else if view === 'retention'}
          <div class="row32">
            <section class="card">
              <header><h2>Who are the {number(data.people)} people?</h2><p class="soft small">Everyone who used it in the last {days} days</p></header>
              <Bars total={data.people} rows={[{ name: 'Already used it before', people: data.life.known }, { name: 'New', people: data.life.fresh }, { name: 'Came back after a long break', people: data.life.back }]} />
              {#if data.life.quiet}<footer>{number(data.life.quiet)} more {data.life.quiet === 1 ? 'person' : 'people'} used it in the {days} days before, but not since.</footer>{/if}
              <Counted of={['people', 'life']} />
            </section>
            <section class="card">
              <header><h2>Do new people come back?</h2><p class="soft small">24% means: of 100 new people who started there, 24 were there again on that day</p></header>
              <Heat cols={BACK} rows={parts.flatMap((p: Part) => [{ name: `${p.platform} any`, where: 'Back on any device', values: p.sum.back, part: p }, { name: `${p.platform} same`, where: `Back on ${PLATFORM[p.platform as Platform]}`, values: p.sum.back_same, part: p }].slice(platform || app.platforms.length === 1 ? 1 : 0))}>{#snippet name(r)}<Plat on={r.part.platform as Platform} /><small class="dev">{r.where}</small>{/snippet}</Heat>
              {#if !platform && app.platforms.length > 1}<footer>Somebody who moves from one device to another looks lost in the second line of each pair, but not in the first.</footer>{/if}
              <Counted of={['fresh', 'back', 'same']} />
            </section>
          </div>
          <section class="card">
            <details class="more">
              <summary>Is it getting better? Week by week</summary>
              <p class="soft small">Each row is the people who were new in that week. Higher numbers further down mean that newer people come back more often.</p>
              {#if data.weeks.length}<Heat cols={BACK} rows={data.weeks.map(w => ({ name: `Week of ${dayName(w.week).slice(4)}`, values: w.back, people: w.people }))}>{#snippet name(r)}{r.name}<small class="dev">{number(r.people)} new</small>{/snippet}</Heat>{:else}<p class="soft">Nobody was new in the last 8 weeks.</p>{/if}
            </details>
            <Counted of={['weeks']} />
          </section>
        {:else if view === 'funnels'}
          {#if names.length > 1}<Funnel {app} {names} {query} />{:else}<Blank icon="reports" title="Too little to compare" text="This needs an app in which people do at least two different things." />{/if}
        {:else if view === 'versions'}
          <section class="card">
            <header><p class="soft small">The version people used last</p></header>
            {#each groups as g (g.platform)}
              <div class="stack tight">
                <h3><Plat on={g.platform} /></h3>
                <Bars total={g.people} rows={g.versions.slice(0, open[g.platform] ? undefined : 4).map(v => ({ name: v.version || 'Not known', note: v.version && v.version === g.last ? 'Newest' : '', people: v.people }))} />
                {#if g.versions.length > 4}<div><button type="button" class="button" aria-expanded={!!open[g.platform]} onclick={() => (open[g.platform] = !open[g.platform])}>{open[g.platform] ? 'Show only 4' : `Show all ${g.versions.length}`}</button></div>{/if}
              </div>
            {:else}
              <p class="soft">This app did not send its version.</p>
            {/each}
            <footer>“Newest” is the newest version that somebody uses. A control can hold back something new from old versions.</footer>
            <Counted of={['version']} />
          </section>
        {:else}
          <section class="card">
            <header><p class="soft small">On a day they use it. The dot is typical: half stay shorter, half longer</p></header>
            <Stay parts={all?.platforms ?? []} />
            <Counted of={['time', 'most', 'average']} />
          </section>
        {/if}
      </div>
    {/if}
  </div>
{:else if error}
  <Blank icon="warn" title="This did not load" text="{error} Nothing is lost, Dwell keeps saving what people do.">
    <button type="button" class="button main" onclick={loadReports}>Try again</button>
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
