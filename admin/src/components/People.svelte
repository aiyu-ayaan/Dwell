<script lang="ts">
  import type { Known } from '../lib/api';
  import { csv, download } from '../lib/csv';
  import { country, number, PLATFORM, when } from '../lib/words';
  import Shell from './Shell.svelte';
  import AppTag from './AppTag.svelte';
  import Blank from './Blank.svelte';
  import Load from './Load.svelte';
  import Plat from './Plat.svelte';
  let typed = $state(''), search = $state(''), timer: ReturnType<typeof setTimeout>;
  function type() { clearTimeout(timer); timer = setTimeout(() => (search = typed.trim()), 300); }
</script>

<Shell page="people" title="People" lead="The 200 who were here last. Apps cannot tell Dwell yet who signed in, so everybody is an unknown visitor, once for each device." filters>
  {#snippet children({ apps, app, days, query, to })}
    {@const find = (id: number) => apps.find(a => a.id === id)}
    <Load path="/people?{query}{search ? `&q=${encodeURIComponent(search)}` : ''}">{#snippet children(list: Known[])}
      <div class="tools"><label class="sr" for="find">Find a visitor</label><input id="find" type="search" placeholder="Search by number, for example 3f2a" bind:value={typed} oninput={type} autocomplete="off" spellcheck="false" />
        <button class="button" disabled={!list.length} onclick={() => download('dwell-people.csv', csv([['Visitor', 'App', 'Used on', 'Version', 'Days used', 'Visits', 'Last seen', 'Country'], ...list.map(p => [p.visitor, find(p.app)?.name ?? '', PLATFORM[p.platform], p.version, p.days, p.visits, new Date(p.last).toISOString(), p.country])]))}>Download this list</button></div>
      {#if list.length}<section class="card" aria-label="People"><div class="scroll"><table><thead><tr><th>Person</th>{#if !app}<th>App</th>{/if}<th>Used on</th><th>Version</th><th class="r">Days used</th><th class="r">Visits</th><th>Last seen</th><th>Country</th></tr></thead>
          <tbody>{#each list as p (p.app + p.visitor)}<tr><td><a class="who" href={to(`/people/person/?of=${p.app}&id=${p.visitor}`)}><span class="face tiny" aria-hidden="true">?</span><span>Unknown visitor<code class="dev">{p.visitor.slice(0, 8)}</code></span></a></td>{#if !app}<td><AppTag app={find(p.app)} /></td>{/if}<td><Plat on={p.platform} /></td><td>{p.version}</td><td class="r">{number(p.days)} of {days}</td><td class="r">{number(p.visits)}</td><td>{when(new Date(p.last).toISOString())}</td><td>{p.country ? country(p.country) : 'Not known'}</td></tr>{/each}</tbody></table></div>
          <footer>Dwell writes down who in your team opens the page of a person.</footer></section>
      {:else}<Blank icon="people" title={search ? 'Nobody matches' : 'Nobody in these days'} text={search ? 'A number has only 0 to 9 and a to f. Try its first characters.' : 'People appear here after they open one of your apps. Choose more days at the top.'} />{/if}
    {/snippet}</Load>
  {/snippet}
</Shell>
