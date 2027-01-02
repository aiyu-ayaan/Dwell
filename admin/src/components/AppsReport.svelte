<!-- Reports of all apps: one card for each app, with what people do most there. A card opens the dashboard of the app. -->
<script lang="ts" module>
  /** Keeps the last seen numbers ready when switching back, while fresh numbers load in parallel. */
  const seen = new Map<string, { usage: Usage | null; overview: Overview | null }>();
</script>

<script lang="ts">
  import { untrack } from 'svelte';
  import { api, Failed, message, type App, type Overview, type Part, type Usage } from '../lib/api';
  import { live } from '../lib/live.svelte';
  import { change, number, sayEvent } from '../lib/words';
  import type { Context } from './Shell.svelte';
  import AppTag from './AppTag.svelte';
  import Counted from './Counted.svelte';
  import Bars from './Bars.svelte';
  import Blank from './Blank.svelte';
  import Delta from './Delta.svelte';
  import FieldEditor from './FieldEditor.svelte';
  import Icon from './Icon.svelte';
  import Icons from './Icons.svelte';
  import Mark from './Mark.svelte';
  import Trend from './Trend.svelte';

  let { apps, owner, days, platform, query, to }: Context = $props();
  const FEW = 3;

  const usagePath = $derived(`/reports/usage?${query}`);
  const overviewPath = $derived(`/reports?${query}`);

  let reportState = $state.raw<{ key: string; usage: Usage | null; overview: Overview | null } | undefined>();
  let error = $state('');
  let staleError = $state('');
  let busy = $state(false);
  let latest = 0;
  let lastLoadedAt = 0;
  let editor = $state<FieldEditor>();

  const data = $derived(reportState?.usage ?? null);
  const all = $derived(reportState?.overview ?? null);

  async function load() {
    const mine = ++latest;
    const uPath = usagePath, oPath = overviewPath, key = `${uPath}|${oPath}`;
    busy = reportState?.key !== key;
    try {
      const [usage, overview] = await Promise.all([
        api<Usage | null>('GET', uPath),
        api<Overview | null>('GET', oPath),
      ]);
      if (mine !== latest) return;
      reportState = { key, usage, overview };
      error = '';
      staleError = '';
      lastLoadedAt = Date.now();
      if (seen.size > 40) seen.clear();
      seen.set(key, { usage, overview });
      live.at = new Date().toLocaleTimeString('en-GB', { hour: '2-digit', minute: '2-digit' });
      live.off = false;
    } catch (e) {
      if (mine !== latest) return;
      if (e instanceof Failed && e.status === 401) return location.replace('/sign-in/');
      const msg = message(e);
      if (reportState?.key !== key) { reportState = undefined; error = msg; }
      else { staleError = msg; live.off = true; }
    }
    busy = false;
  }

  $effect(() => {
    const key = `${usagePath}|${overviewPath}`;
    untrack(() => {
      if (seen.has(key)) {
        const cached = seen.get(key)!;
        reportState = { key, usage: cached.usage, overview: cached.overview };
      }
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

  const part = (a: App) => all?.apps.find(p => p.app === a.id);
  const actionsFor = (a: App) => data?.actions.filter(x => x.app === a.id) ?? [];

  const used = $derived(
    apps
      .map(a => ({ app: a, part: part(a), actions: actionsFor(a) }))
      .filter((r): r is { app: App; part: Part; actions: Usage['actions'] } => !!r.part?.sum.people)
      .sort((a, b) => b.part.sum.people - a.part.sum.people)
  );
  const quiet = $derived(apps.filter(a => !(part(a)?.sum.people ?? 0)));
  const mine = $derived(apps.filter(a => a.role !== 'viewer'));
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

    <div class="line">
      <p class="soft">Choose an app to open its dashboard</p>
      <div class="actions">
        {#if mine.length}<button type="button" class="button main" onclick={() => editor?.write()}><Icon name="plus" />Add custom field</button>{/if}
        {#if owner}<a class="button" href="/add/">Add app</a>{/if}
      </div>
    </div>

    {#if used.length}
      <ul class="tiles">
        {#each used as { app: a, part: s, actions: did } (a.id)}
          <li class="card" style:--x="var(--app{a.tone})">
            <header class="line">
              <h2 class="with"><Mark app={a} /><a href={to('/reports/', a.id)}>{a.name}</a></h2>
              <Icons on={a.platforms.filter(p => !platform || p === platform)} />
            </header>
            <div class="line">
              <p class="answer"><strong>{number(s.sum.people)}</strong> {s.sum.people === 1 ? 'person' : 'people'} {#if s.sum.before.people >= 5}<Delta value={change(s.sum.people, s.sum.before.people)} />{/if}</p>
              <Trend values={s.days.people} />
            </div>
            <Bars total={s.sum.people} rows={did.slice(0, FEW).map(x => ({ name: sayEvent(x.name, a), people: x.people }))} />
            <footer class="line">
              <span>{did.length > FEW ? `and ${did.length - FEW} more` : ''}</span>
              <span class="with">Open dashboard<Icon name="next" /></span>
            </footer>
          </li>
        {/each}
      </ul>
      <Counted of={['people', 'change', 'did']} />
    {:else if !quiet.length}
      <Blank icon="apps" title="Add your first app" text={owner ? 'Then a developer connects it, and you see reports here once people use it.' : 'An owner has to add an app, or give you access to one.'}>
        {#if owner}<a class="button main" href="/add/">Add app</a>{/if}
      </Blank>
    {:else}
      <Blank icon="reports" title="Nobody used an app in these days" text="Nobody used any of your apps in the last {days} days. Choose more days at the top." />
    {/if}

    {#if quiet.length}
      <section class="card">
        <header><h2>Nobody in these days</h2></header>
        <ul class="rows">
          {#each quiet as a (a.id)}
            <li class="line">
              <AppTag app={a} />
              {#if a.connected.length}<a class="link" href={to('/reports/', a.id)}>Open</a>{:else if owner}<a class="button" href="/add/?connect={a.id}">Connect it</a>{:else}<span class="soft">Not connected yet</span>{/if}
            </li>
          {/each}
        </ul>
      </section>
    {/if}

    <FieldEditor bind:this={editor} apps={mine} reload={(a, key) => location.assign(`${to(`/reports/?${new URLSearchParams({ field: key ?? '' })}`, a.id)}#view-fields`)} />
  </div>
{:else if error}
  <Blank icon="warn" title="This did not load" text="{error} Nothing is lost, Dwell keeps saving what people do.">
    <button type="button" class="button main" onclick={load}>Try again</button>
  </Blank>
{:else}
  <div class="skeleton" role="status" aria-label="Loading">
    <span class="sr">Loading</span>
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
