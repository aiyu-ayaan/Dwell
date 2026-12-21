<script lang="ts">
  import type { Report } from '../lib/api';
  import { country, number, PLATFORM } from '../lib/words';
  import Shell from './Shell.svelte';
  import Numbers from './Numbers.svelte';
  import Choose from './Choose.svelte';
  import Bars from './Bars.svelte';
  const places = (r: Report) => [...r.countries.map(c => ({ name: country(c.country), people: c.people })), { name: 'Places with fewer than 10 people', people: r.small_countries }, { name: 'Not known', people: r.unknown_countries }].filter(p => p.people);
</script>

<Shell page="reports" title="Reports">
  {#snippet children({ apps, app })}
    {#if !app}<Choose {apps} text="Reports are about one app at a time." />{:else}
      <Numbers {app}>{#snippet children(r, only)}
        {#if !r.people}<section class="blank"><h2>Nothing in these days</h2><p class="soft">Choose more days, or all devices.</p></section>{:else}
          <section class="card"><header><h2>What do people do?</h2><p class="soft">Each person counts once, however often they do it.</p></header>
            <div class="scroll"><table><thead><tr><th>What they did</th><th class="r">People</th><th class="r">Share of people</th><th class="r">Times</th></tr></thead>
              <tbody>{#each r.actions as a (a.name)}<tr><td><code>{a.name}</code></td><td class="r"><strong>{number(a.people)}</strong></td><td class="r">{Math.round(a.people / r.people * 100)}%</td><td class="r">{number(a.times)}</td></tr>{/each}</tbody></table></div></section>
          <div class="two">
            <section class="card"><header><h2>Where do they use it?</h2></header>
              {#if app.platforms.length > 1 && !only}<Bars total={r.people} rows={r.platforms.map(p => ({ name: PLATFORM[p.platform], people: p.people }))} />{:else}<p class="soft">On {PLATFORM[only ?? app.platforms[0]]}.</p>{/if}</section>
            <section class="card"><header><h2>Which countries?</h2><p class="soft">The country where somebody was on most days.</p></header><Bars total={r.people} rows={places(r)} /><footer>Places are found with <a href="https://db-ip.com" rel="noreferrer">IP Geolocation by DB-IP</a>.</footer></section>
          </div>
          <section class="card"><header><h2>Which version do people have?</h2><p class="soft">The one they used last.</p></header>
            <div class="two">{#each [...new Set(r.versions.map(v => v.platform))] as p (p)}{@const list = r.versions.filter(v => v.platform === p)}
              <div><h3>{PLATFORM[p]}</h3><Bars total={list.reduce((n, v) => n + v.people, 0)} rows={list.map(v => ({ name: v.version || 'Not known', people: v.people }))} /></div>{/each}</div></section>
        {/if}
      {/snippet}</Numbers>
    {/if}
  {/snippet}
</Shell>
