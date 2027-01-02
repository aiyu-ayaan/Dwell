<!-- How many stars people give: on average, how often each, and apart by app or by device. -->
<script lang="ts">
  import type { App, Platform, Rating } from '../lib/api';
  import { rate, stars } from '../lib/ratings';
  import { number, percent, PLATFORM, PLATFORMS } from '../lib/words';
  import AppTag from './AppTag.svelte';
  import Counted from './Counted.svelte';
  import Load from './Load.svelte';
  import Plat from './Plat.svelte';
  import Stars from './Stars.svelte';
  /** `brief`: one line for a card that is about something else. */
  let { apps, app, dev, platform, brief = false }: { apps: App[]; app: App | undefined; dev: boolean; platform?: Platform; brief?: boolean } = $props();
  const people = (n: number) => `${number(n)} ${n === 1 ? 'rating' : 'ratings'}`;
  const parts = (rows: Rating[]) => (app ? PLATFORMS.map(p => ({ id: p as string | number, app: undefined, platform: p, ...rate(rows.filter(r => r.platform === p)) }))
    : apps.map(a => ({ id: a.id as string | number, app: a, platform: undefined, ...rate(rows.filter(r => r.app === a.id)) })).sort((a, b) => (b.average ?? 0) - (a.average ?? 0))).filter(p => p.count);
</script>

<Load path="/feedback/ratings{app ? `?app=${app.id}` : dev ? '?dev=true' : ''}" every={brief ? 0 : 30} small>
  {#snippet children(all: Rating[])}
    {const rows = $derived(platform ? all.filter(r => r.platform === platform) : all)}
    {const sum = $derived(rate(rows))}
    {#if brief}
      {#if sum.average !== null}<p class="brief"><strong>{stars(sum.average)}</strong><Stars value={sum.average} /><span class="soft small">out of 5, from {people(sum.count)}</span></p>{/if}
    {:else}
      <section class="card" aria-labelledby="ratings">
        {#if sum.average === null}
          <h2 id="ratings">No ratings yet</h2>
          <p class="soft">When somebody gives one to five stars in the feedback form of {app ? app.name : 'an app'}, the average appears here.</p>
        {:else}
          {const recent = $derived(rate(rows, 'recent'))}
          {const list = $derived(parts(rows))}
          <h2 id="ratings">How do people rate {app ? app.name : apps.length === 1 ? apps[0].name : 'your apps'}?</h2>
          <div class="grid">
            <div class="sum">
              <p><strong>{stars(sum.average)}</strong> <span class="soft">out of 5</span></p>
              <Stars value={sum.average} />
              <p class="soft small">From {people(sum.count)}.<br />{recent.average === null ? 'None in the last 30 days.' : `Last 30 days: ${stars(recent.average)} from ${people(recent.count)}.`}</p>
            </div>
            <ul class="scores" aria-label="How often each rating was given">{#each sum.scores as n, i (i)}
              <li><span>{5 - i}<span class="sr"> out of 5: </span></span><span class="track" aria-hidden="true"><i style:width="{n / sum.count * 100}%"></i></span><b>{number(n)}</b><span class="soft">{percent(n, sum.count)}</span></li>{/each}</ul>
            {#if list.length > 1}
              <ul class="parts" aria-label={app ? 'Each device' : 'Each app'}>{#each list as p (p.id)}
                <li>{#if p.app}<AppTag app={p.app} />{:else}<Plat on={p.platform!} />{/if}<span class="with"><Stars value={p.average!} /><b>{stars(p.average!)}</b></span><span class="soft small">{people(p.count)}</span></li>{/each}</ul>
            {/if}
          </div>
          <Counted of={['rating']} />
        {/if}
      </section>
    {/if}
  {/snippet}
</Load>

<style>
  .grid { display: grid; grid-template-columns: auto minmax(0, 1fr) minmax(0, 1.1fr); gap: 1.25rem 2.5rem; align-items: start; } .grid:not(:has(.parts)) { grid-template-columns: auto minmax(0, 32rem); }
  .sum { display: grid; gap: .5rem; font-size: 1.25rem; } .sum p { font-size: .9375rem; } .sum p.small { font-size: .8125rem; } .sum strong { font-size: 3.25rem; line-height: 1; font-weight: var(--title); letter-spacing: -.04em; }
  .scores, .parts { display: grid; } .scores li { display: grid; grid-template-columns: .75rem minmax(0, 1fr) 2.5rem 3rem; gap: .75rem; align-items: center; min-height: 1.5rem; } .scores li > :nth-child(n+3) { text-align: right; } .scores .soft { font-size: .8125rem; }
  .track { height: 6px; margin: 0; border-radius: 3px; background: var(--raised); overflow: hidden; } .track i { position: static; display: block; height: 100%; border-radius: 3px; background: var(--ink); }
  .parts { border-left: 1px solid var(--hair); padding-left: 2.5rem; } .parts li { display: grid; grid-template-columns: minmax(0, 1fr) auto 6rem; gap: .5rem 1rem; align-items: center; min-height: 2.125rem; } .parts li > :last-child { text-align: right; } .parts .with { gap: .5rem; } .parts :global(.tag) { white-space: normal; overflow-wrap: anywhere; }
  .brief { display: flex; flex-wrap: wrap; align-items: center; gap: .25rem .6rem; } .brief strong { font-size: 1.75rem; line-height: 1.2; font-weight: var(--title); letter-spacing: -.03em; }
  @media (max-width: 72rem) { .grid, .grid:not(:has(.parts)) { grid-template-columns: auto minmax(0, 1fr); } .parts { grid-column: 1 / -1; border-left: 0; padding-left: 0; border-top: 1px solid var(--hair); padding-top: .75rem; } }
  @media (max-width: 34rem) { .grid, .grid:not(:has(.parts)) { grid-template-columns: minmax(0, 1fr); } .parts li { grid-template-columns: minmax(0, 1fr) auto; } .parts li > :last-child { grid-column: 1 / -1; text-align: left; margin-top: -.5rem; padding-bottom: .5rem; } }
</style>
