<!-- One thing people do: how it develops, split by device or by a custom field, and every custom field that is sent with it. -->
<script lang="ts" module>
  /** Keeps the last seen numbers ready when switching back, while fresh numbers load in parallel. */
  const seen = new Map<string, unknown>();
</script>

<script lang="ts">
  import { untrack } from 'svelte';
  import { api, Failed, message, type App, type EventNumbers, type EventPart, type Field, type Platform } from '../lib/api';
  import { live } from '../lib/live.svelte';
  import { change, decimal, nameField, number, outOf, PLATFORM, sayField } from '../lib/words';
  import type { Context } from './Shell.svelte';
  import Bars from './Bars.svelte';
  import Counted from './Counted.svelte';
  import Blank from './Blank.svelte';
  import Chart, { type Line } from './Chart.svelte';
  import Delta from './Delta.svelte';
  import FieldEditor from './FieldEditor.svelte';
  import FieldValues from './FieldValues.svelte';
  import Icon from './Icon.svelte';

  let { app, name, by, split, days, platform, query, to }: Omit<Context, 'app'> & {
    app: App;
    name: string;
    /** The key of a custom field, or empty for devices. */
    by: string;
    split: (key: string) => void;
  } = $props();

  const METRICS = [
    ['people', 'People', 'Who did it at least once that day.'],
    ['times', 'Times', 'How often it was done.'],
    ['each', 'Per person', 'How often one person did it that day, on average.'],
  ] as const;
  type Shown = (typeof METRICS)[number][0];
  const COLOURS = ['var(--app1)', 'var(--app2)', 'var(--app3)'];

  const eventPath = $derived(`/reports/event?${query}&${new URLSearchParams({ name, ...(by && { by }) })}`);
  const fieldsPath = $derived(`/apps/${app.id}/fields`);

  let eventState = $state.raw<{ key: string; value: EventNumbers } | undefined>();
  let fieldsState = $state.raw<{ key: string; value: Field[] } | undefined>();
  let error = $state('');
  let staleError = $state('');
  let busy = $state(false);
  let latestEvent = 0;
  let latestFields = 0;
  let lastLoadedAt = 0;

  let metric = $state<Shown>('people');
  let tabs = $state<HTMLElement>();
  let editor = $state<FieldEditor>();

  const data = $derived(eventState?.value);
  const fields = $derived(fieldsState?.key === fieldsPath ? fieldsState.value : []);

  async function loadEvent() {
    const mine = ++latestEvent;
    const ePath = eventPath;
    busy = eventState?.key !== ePath;
    try {
      const value = await api<EventNumbers>('GET', ePath);
      if (mine !== latestEvent) return;
      eventState = { key: ePath, value };
      error = '';
      staleError = '';
      lastLoadedAt = Date.now();
      if (seen.size > 60) seen.clear();
      seen.set(ePath, value);
      live.at = new Date().toLocaleTimeString('en-GB', { hour: '2-digit', minute: '2-digit' });
      live.off = false;
    } catch (e) {
      if (mine !== latestEvent) return;
      if (e instanceof Failed && e.status === 401) return location.replace('/sign-in/');
      const msg = message(e);
      if (eventState?.key !== ePath) { eventState = undefined; error = msg; }
      else { staleError = msg; live.off = true; }
    }
    busy = false;
  }

  async function loadFields() {
    const mine = ++latestFields;
    const fPath = fieldsPath;
    try {
      const value = await api<Field[]>('GET', fPath);
      if (mine !== latestFields) return;
      fieldsState = { key: fPath, value };
      seen.set(fPath, value);
    } catch (e) {
      if (mine !== latestFields) return;
      if (e instanceof Failed && e.status === 401) return location.replace('/sign-in/');
    }
  }

  $effect(() => {
    const ePath = eventPath;
    untrack(() => {
      if (seen.has(ePath)) eventState = { key: ePath, value: seen.get(ePath) as EventNumbers };
      loadEvent();
    });

    const intervalMs = 30_000;
    let timer: ReturnType<typeof setInterval> | undefined;
    const start = () => {
      if (timer || document.hidden) return;
      timer = setInterval(() => { if (!document.hidden) loadEvent(); }, intervalMs);
    };
    const stop = () => {
      if (!timer) return;
      clearInterval(timer);
      timer = undefined;
    };
    const onVisibility = () => {
      if (document.hidden) stop();
      else {
        if (Date.now() - lastLoadedAt >= intervalMs) loadEvent();
        start();
      }
    };

    start();
    document.addEventListener('visibilitychange', onVisibility);
    return () => {
      latestEvent++;
      stop();
      document.removeEventListener('visibilitychange', onVisibility);
    };
  });

  // Static custom fields metadata: fetched in parallel with event numbers, never polled every 30s.
  $effect(() => {
    const fPath = fieldsPath;
    untrack(() => {
      if (seen.has(fPath)) fieldsState = { key: fPath, value: seen.get(fPath) as Field[] };
      loadFields();
    });
    return () => { latestFields++; };
  });

  const mine = $derived(fields.filter(f => f.events.includes(name)));
  const mayChange = $derived(app.role !== 'viewer');
  const shown = $derived(METRICS.find(([id]) => id === metric)!);
  const value = (id: Shown, of: { people: number; times: number }) => id === 'each' ? of.times / Math.max(1, of.people) : of[id];
  const say = (id: Shown, n: number) => id === 'each' ? decimal(Math.round(n * 10) / 10) : number(n);
  const daily = (d: EventPart['days']) => metric === 'each' ? d.times.map((n, i) => n / Math.max(1, d.people[i])) : d[metric];
  const field = $derived(fields.find(f => f.key === by));
  const lines = $derived.by((): Line[] => {
    if (!data) return [];
    const all: Line = { name: platform ? PLATFORM[platform] : 'Everyone', color: platform ? `var(--${platform})` : 'var(--ink)', icon: platform, values: daily(data.all.days) };
    if (by) return [all, ...data.values.map((v, i) => ({ name: sayField(v.value, field?.unit), color: COLOURS[i], values: daily(v.days) }))];
    return [all, ...(!platform && data.platforms.length > 1 ? data.platforms.map(p => ({ name: PLATFORM[p.platform as Platform], color: `var(--${p.platform})`, icon: p.platform as Platform, values: daily(p.days) })) : [])];
  });

  function key(e: KeyboardEvent) {
    let i = METRICS.findIndex(([id]) => id === metric);
    if (e.key === 'ArrowLeft') i = (i - 1 + METRICS.length) % METRICS.length;
    else if (e.key === 'ArrowRight') i = (i + 1) % METRICS.length;
    else if (e.key === 'Home') i = 0;
    else if (e.key === 'End') i = METRICS.length - 1;
    else return;
    e.preventDefault();
    metric = METRICS[i][0];
    (tabs?.children[i] as HTMLElement | undefined)?.focus();
  }

  const example = $derived(`{ "name": ${JSON.stringify(name)}, "props": { ${mine.length ? mine.map(f => `${JSON.stringify(f.key)}: ${f.kind === 'number' ? '12' : f.kind === 'switch' ? 'true' : '"..."'}`).join(', ') : '"format": "pdf"'} } }`);
</script>

{#if data}
  <div class={['stack', busy && 'busy']} aria-busy={busy}>
    {#if staleError}
      <div class="notice" role="status">
        <Icon name="warn" />
        <p>Showing earlier numbers. {staleError}</p>
        <button type="button" class="button" onclick={loadEvent}>Try again</button>
      </div>
    {/if}

    {#if !data.all.times}
      <Blank icon="reports" title="Nobody did this in these days" text="Choose more days, or all devices, at the top." />
    {:else}
      <p class="say">{outOf(data.all.people, data.everyone)} people who used {app.name}{platform ? ` on ${PLATFORM[platform]}` : ''} in the last {days} days did this. <code class="soft small">{name}</code></p>
      <section class="card flush" aria-label="Key numbers">
        <div class="kpis three" role="tablist" aria-label="Number shown in the chart" bind:this={tabs}>
          {#each METRICS as [id, title] (id)}
            <button type="button" role="tab" aria-selected={id === metric} aria-controls="chart" tabindex={id === metric ? 0 : -1} onclick={() => (metric = id)} onkeydown={key}>
              <span>{title}</span>
              <strong>{say(id, value(id, data.all))}</strong>
              {#if data.all.before.people >= 5}<Delta value={change(value(id, data.all), value(id, data.all.before))} />{/if}
            </button>
          {/each}
        </div>
        <div class="in" id="chart" role="tabpanel" aria-label={shown[1]}>
          <Chart {lines} days={data.days} label={shown[1]} help={shown[2]} show={n => say(metric, n)}>
            {#snippet side()}
              {#if mine.length}
                <label class="with small">Split by
                  <select value={by} onchange={e => split(e.currentTarget.value)}>
                    <option value="">Device</option>
                    {#each mine as f (f.key)}<option value={f.key}>{nameField(f)}</option>{/each}
                  </select>
                </label>
              {/if}
            {/snippet}
          </Chart>
        </div>
        <footer><Counted of={['did', 'times', 'change']} /></footer>
      </section>

      <header class="line">
        <div><h2>Custom fields</h2><p class="soft small">What was sent with it, and by how many people</p></div>
        {#if mayChange}<button type="button" class="button" onclick={() => editor?.write()}><Icon name="plus" />Add custom field</button>{/if}
      </header>
      {#if mine.length}
        <div class="two">{#each mine as f (f.key)}<FieldValues field={f} event={name} {query} edit={mayChange ? () => editor?.write(f) : undefined} />{/each}</div>
      {:else}
        <section class="card"><p class="soft">Nothing is sent with it yet. For example, an export could say its format. New fields appear here by themselves.</p></section>
      {/if}

      {#if !platform && data.platforms.length > 1}
        <section class="card">
          <header><h2>On which devices?</h2><p class="soft small">Somebody who did it on two devices is in both lines</p></header>
          <Bars total={data.all.people} rows={data.platforms.map(p => ({ name: PLATFORM[p.platform as Platform], note: `${number(p.times)} times`, people: p.people }))} />
          <Counted of={['did', 'times']} />
        </section>
      {/if}

      <section class="card">
        <details class="more">
          <summary>For your developer: how to send this with custom fields</summary>
          <pre>{example}</pre>
          <p class="soft small">Text, numbers, and true or false work best. Never send names, email addresses or passwords. {#if fields.some(f => !f.kind)}Planned, but nothing has arrived: {fields.filter(f => !f.kind).map(f => `${nameField(f)} (${f.key})`).join(', ')}. {/if}<a href="{to('/reports/')}#view-fields">All custom fields of this app</a></p>
        </details>
      </section>
    {/if}
    <FieldEditor bind:this={editor} list={fields} reload={loadFields} {app} />
  </div>
{:else if error}
  <Blank icon="warn" title="This did not load" text="{error} Nothing is lost, Dwell keeps saving what people do.">
    <button type="button" class="button main" onclick={loadEvent}>Try again</button>
  </Blank>
{:else}
  <div class="skeleton" role="status" aria-label="Loading">
    <span class="sr">Loading</span>
    <div class="skel-card skel-hero" aria-hidden="true">
      <div class="skel-kpis">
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
    </div>
  </div>
{/if}
