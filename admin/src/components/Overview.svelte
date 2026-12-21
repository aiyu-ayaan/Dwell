<script lang="ts">
  import { api, message, type App, type Feedback } from '../lib/api';
  import { change, number, PLATFORM } from '../lib/words';
  import Shell from './Shell.svelte';
  import Numbers from './Numbers.svelte';
  import Chart from './Chart.svelte';
  import Icon from './Icon.svelte';
  import Delta from './Delta.svelte';
  type Row = { app: number; people: number; before: number; fresh: number };
  let shows = $state<'people' | 'visits'>('people');
  const latest = async (app: App) => (await api<Feedback[]>('GET', `/feedback?app=${app.id}`)).slice(0, 3);
</script>

<Shell page="overview" title="Overview">
  {#snippet children({ apps, app, owner })}
    {#if !apps.length}
      <section class="blank"><h2>Add your first app</h2><p class="soft">{owner ? 'Then a developer connects it, and you see people here a few seconds after somebody opens it.' : 'An owner has to add an app, or give you access to one.'}</p>{#if owner}<a class="button main" href="/apps/#new">Add app</a>{/if}</section>
    {:else if !app}
      {#await api<Row[]>('GET', '/reports?days=30')}<p class="soft" role="status">Loading</p>
      {:then rows}
        <section class="card"><header><h2>Your apps in the last 30 days</h2><p class="soft">Each app on its own. The numbers cannot be added up, because one person can use several apps.</p></header>
          <div class="scroll"><table>
            <thead><tr><th>App</th><th>Used on</th><th class="r">People</th><th class="r">Change</th><th class="r">New people</th><th class="r">New feedback</th></tr></thead>
            <tbody>{#each apps as a (a.id)}{@const r = rows.find(r => r.app === a.id)}
              <tr><td><a href="/?app={a.id}">{a.name}</a></td><td><span class="devices">{#each a.platforms as p (p)}<span title={PLATFORM[p]}><Icon name={p} /><span class="sr">{PLATFORM[p]}</span></span>{/each}</span></td>
                <td class="r"><strong>{number(r?.people ?? 0)}</strong></td><td class="r"><Delta value={r ? change(r.people, r.before) : null} /></td><td class="r">{number(r?.fresh ?? 0)}</td><td class="r">{a.open_feedback ? number(a.open_feedback) : ''}</td></tr>{/each}</tbody>
          </table></div></section>
      {:catch e}<p class="bad" role="alert">{message(e)}</p>{/await}
    {:else}
      <Numbers {app}>{#snippet children(r)}
        {#if !r.people && !r.before}
          <section class="blank"><h2>Nobody used {app.name} yet</h2><p class="soft">Give the key of this app to a developer. People appear here a few seconds after somebody opens the app.</p><a class="button main" href="/apps/">Show the key</a></section>
        {:else}
          <section class="card">
            <div class="kpis">
              <button aria-pressed={shows === 'people'} onclick={() => (shows = 'people')}><span>People</span><strong>{number(r.people)}</strong><Delta value={change(r.people, r.before)} /></button>
              <button aria-pressed={shows === 'visits'} onclick={() => (shows = 'visits')}><span>Visits</span><strong>{number(r.visits)}</strong></button>
              <div><span>New people</span><strong>{number(r.fresh)}</strong></div>
              <div><span>Here in the last 5 minutes</span><strong>{number(r.now)}</strong></div>
            </div>
            <Chart label={shows === 'people' ? 'People' : 'Visits'} days={r.days.map(d => ({ day: d.day, value: d[shows] }))} />
            <footer>{shows === 'people' ? 'People who used it at least once that day. Someone counts once for each device until apps can tell Dwell who signed in.' : 'How many times it was used that day. One person can visit often.'}</footer>
          </section>
        {/if}
        <section class="card"><header><h2>Latest feedback</h2></header>
          {#await latest(app)}<p class="soft">Loading</p>{:then list}
            {#if list.length}<ul class="rows">{#each list as f (f.id)}<li><p>{f.message || `Rated ${f.score} of 5`}</p><span class="soft small">{PLATFORM[f.platform]} {f.version}</span></li>{/each}</ul><footer><a href="/feedback/?app={app.id}">All feedback</a></footer>
            {:else}<p class="soft">Nothing new.</p>{/if}
          {:catch e}<p class="bad" role="alert">{message(e)}</p>{/await}</section>
      {/snippet}</Numbers>
    {/if}
  {/snippet}
</Shell>
