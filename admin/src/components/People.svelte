<script lang="ts">
  import type { Known } from '../lib/api';
  import { csv, download } from '../lib/csv';
  import { country, number, PLATFORM, when } from '../lib/words';
  import Shell from './Shell.svelte';
  import AppTag from './AppTag.svelte';
  import Blank from './Blank.svelte';
  import Load from './Load.svelte';
  import Icons from './Icons.svelte';
  let typed = $state(''), search = $state(''), timer: ReturnType<typeof setTimeout>;
  function type() { clearTimeout(timer); timer = setTimeout(() => (search = typed.trim()), 300); }
</script>

<Shell page="people" title="People" lead="The 200 who were here last. Somebody who signed in is one line with all their devices. Everybody else is an unknown visitor, once for each device." filters>
  {#snippet children({ apps, app, days, query, to })}
    {@const find = (id: number) => apps.find(a => a.id === id)}
    <Load path="/people?{query}{search ? `&q=${encodeURIComponent(search)}` : ''}">{#snippet children(list: Known[])}
      <div class="tools"><label class="sr" for="find">Find a person</label><input id="find" type="search" placeholder="Search by your own ID or by number" bind:value={typed} oninput={type} autocomplete="off" spellcheck="false" />
        <button class="button" disabled={!list.length} onclick={() => download('dwell-people.csv', csv([['Person', 'Your own ID', 'App', 'Used on', 'Version', 'Days used', 'Visits', 'Last seen', 'Country'], ...list.map(p => [p.visitor, p.user ?? '', find(p.app)?.name ?? '', p.platforms.map(x => PLATFORM[x]).join(' '), p.version, p.days, p.visits, new Date(p.last).toISOString(), p.country])]))}>Download this list</button></div>
      {#if list.length}<section class="card" aria-label="People"><div class="scroll"><table><thead><tr><th>Person</th>{#if !app}<th>App</th>{/if}<th>Used on</th><th>Version</th><th class="r">Days used</th><th class="r">Visits</th><th>Last seen</th><th>Country</th></tr></thead>
          <tbody>{#each list as p (p.app + p.visitor)}<tr><td><a class="who" href={to(`/people/person/?of=${p.app}&id=${p.visitor}`)}><span class="face tiny" aria-hidden="true">{p.user ? p.user.slice(0, 1).toUpperCase() : '?'}</span><span>{p.user ?? 'Unknown visitor'}<code class="dev">{p.visitor.slice(0, 8)}</code></span></a></td>{#if !app}<td><AppTag app={find(p.app)} /></td>{/if}<td><Icons on={p.platforms} /></td><td>{p.version}</td><td class="r">{number(p.days)} of {days}</td><td class="r">{number(p.visits)}</td><td>{when(new Date(p.last).toISOString())}</td><td>{p.country ? country(p.country) : 'Not known'}</td></tr>{/each}</tbody></table></div>
          <footer>Dwell writes down who in your team opens the page of a person.</footer></section>
      {:else}<Blank icon="people" title={search ? 'Nobody matches' : 'Nobody in these days'} text={search ? 'Try the first characters of your own ID, or of the number.' : 'People appear here after they open one of your apps. Choose more days at the top.'} />{/if}
    {/snippet}</Load>
  {/snippet}
</Shell>
