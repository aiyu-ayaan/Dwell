<script lang="ts">
  import type { App, Devices, Path, Platform } from '../lib/api';
  import { moves } from '../lib/paths';
  import { number, percent, PLATFORM, sayEvent } from '../lib/words';
  import type { Context } from './Shell.svelte';
  import AppTag from './AppTag.svelte';
  import Counted from './Counted.svelte';
  import Blank from './Blank.svelte';
  import Heat from './Heat.svelte';
  import Icon from './Icon.svelte';
  import Mark from './Mark.svelte';
  import Overlap from './Overlap.svelte';
  import Plat from './Plat.svelte';

  let { data, apps, app, platform, platforms }: Context & { data: Devices | null } = $props();
  const on = $derived(platform ? [platform] : platforms);
  const several = $derived(on.length > 1);
  const count = (a: number, p: Platform | '') => data?.people.find(x => x.app === a && x.platform === p)?.people ?? 0;
  const total = $derived(count(0, ''));
  const used = $derived(apps.filter(a => count(a.id, '')).sort((a, b) => count(b.id, '') - count(a.id, '')));
  const platformMoves = $derived(moves(data?.platforms ?? []));
  const platformMovesSum = $derived(platformMoves.reduce((n, m) => n + m.people, 0));
  const appMoves = $derived(moves(data?.apps ?? []));
  const appMovesSum = $derived(appMoves.reduce((n, m) => n + m.people, 0));

  /** Out of 100 people on that device in that app, how many did this. */
  const grid = $derived((app ? [app] : used).flatMap(a => {
    const names = [...new Set((data?.actions ?? []).filter(x => x.app === a.id).map(x => x.name))].slice(0, app ? 12 : 2);
    return names.map(n => ({
      name: `${a.id} ${n}`,
      event: n,
      app: a,
      values: on.map(p => {
        const x = data!.actions.find(x => x.app === a.id && x.name === n && x.platform === p);
        const all = count(a.id, p);
        return x && all ? Math.round(x.people / all * 100) : null;
      }),
    }));
  }));
</script>

{#snippet table(list: Path[], of: 'platform' | 'app', sum: number)}
  {#if list.length}
    <div class="scroll">
      <table>
        <thead><tr><th scope="col">First, then</th><th scope="col" class="r">People</th><th scope="col" class="r">Share</th></tr></thead>
        <tbody>
          {#each list as m (m.path.join())}
            <tr>
              <td><span class="with">{#each m.path as k, i (k)}{#if i}<Icon name="next" /><span class="sr">then</span>{/if}{#if of === 'platform'}<Plat on={k as Platform} />{:else}<AppTag app={apps.find((a: App) => String(a.id) === k)} />{/if}{/each}</span></td>
              <td class="r">{number(m.people)}</td>
              <td class="r">{percent(m.people, sum)}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  {:else}
    <p class="soft">Nobody used a second one in these days.</p>
  {/if}
{/snippet}

{#if !data || !total}
  <Blank icon="devices" title="Nobody in these days" text="People appear here after they open a connected app. Choose more days at the top." />
{:else}
  <section class="card" aria-label="People on each">
    <header><h2>How many people use each?</h2><p class="soft small">Out of {number(total)} people</p></header>
    <ul>
      {#each on as p (p)}
        <li class="reach" style:--c="var(--{p})" style:--part="{count(0, p) / total * 100}%"><Plat on={p} /><i aria-hidden="true"></i><strong>{number(count(0, p))}</strong><span class="soft">{percent(count(0, p), total)}</span></li>
      {/each}
    </ul>
    {#if several}<footer>Together this can be more than 100%, because one person can use several.</footer>{/if}
    <Counted of={['people', 'devices']} />
  </section>

  {#if several}
    <div class="row32">
      <section class="card">
        <header><h2>Do people use more than one?</h2><p class="soft small">Each person is in one row only</p></header>
        <Overlap paths={data.platforms} kinds={on} />
        <footer>Dwell knows it is the same person only when the app says so. It never guesses.</footer>
        <Counted of={['mix']} />
      </section>
      <section class="card">
        <header><h2>Where do people start?</h2><p class="soft small">What they used first, and what they added later</p></header>
        {@render table(platformMoves, 'platform', platformMovesSum)}
        <footer>Someone who uses all three is in two rows.</footer>
        <Counted of={['order']} />
      </section>
    </div>
  {:else if app && app.platforms.length === 1}
    <div class="notice">
      <Icon name={app.platforms[0]} />
      <p><strong>{app.name} runs on {PLATFORM[app.platforms[0]]} only.</strong> <span class="soft">Add another to see who uses both.</span></p>
      {#if app.role !== 'viewer'}<a class="button" href="/settings/app/?id={app.id}">Add web, desktop or Android</a>{/if}
    </div>
  {/if}

  {#if !app && used.length > 1}
    <div class="row32">
      <section class="card">
        <header><h2>Each app</h2><p class="soft small">Someone who uses two apps is in both rows</p></header>
        <div class="scroll">
          <table>
            <thead><tr><th scope="col">App</th>{#each on as p (p)}<th scope="col" class="r">{PLATFORM[p]}</th>{/each}</tr></thead>
            <tbody>
              {#each used as a (a.id)}
                <tr>
                  <td><AppTag app={a} /></td>
                  {#each on as p (p)}<td class="r">{#if a.platforms.includes(p)}{number(count(a.id, p))}{:else}<span class="soft">None</span>{/if}</td>{/each}
                </tr>
              {/each}
              <tr>
                <td><strong>Everyone, counted once</strong></td>
                {#each on as p (p)}<td class="r"><strong>{number(count(0, p))}</strong></td>{/each}
              </tr>
            </tbody>
          </table>
        </div>
        <Counted of={['people', 'devices']} />
      </section>
      <section class="card">
        <header><h2>Which app do people start with?</h2><p class="soft small">What they used first, and what they added later</p></header>
        {@render table(appMoves, 'app', appMovesSum)}
        <Counted of={['order']} />
      </section>
    </div>
  {/if}

  <section class="card">
    <header><h2>What do people do where?</h2><p class="soft small">Out of 100 people on each, how many did this</p></header>
    <Heat cols={on.map(p => PLATFORM[p])} rows={grid} none="Not there">
      {#snippet name(r)}
        <span class="tag">{#if !app}<Mark app={r.app} tiny /><span class="sr">{r.app.name}: </span>{/if}{sayEvent(r.event, r.app)}</span>
        {#if sayEvent(r.event, r.app) !== r.event}<small class="dev mono">{r.event}</small>{/if}
      {/snippet}
    </Heat>
    <footer>{app ? several ? 'A big difference can mean that something is hard to find there, or not needed there.' : '' : 'The two most common things in each app. Choose one app to see more.'}</footer>
    <Counted of={['did']} />
  </section>
{/if}
