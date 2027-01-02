<script lang="ts">
  import { api, message, type App } from '../lib/api';
  import { note } from '../lib/toast.svelte';
  import { looksDev, number } from '../lib/words';
  import Settings from './Settings.svelte';
  import Blank from './Blank.svelte';
  import Icon from './Icon.svelte';
  import Icons from './Icons.svelte';
  import Mark from './Mark.svelte';
  import Overdue from './Overdue.svelte';
  import { deleteApp } from '../lib/delete';
  import Confirm from './Confirm.svelte';
  let confirm: Confirm, moving = $state(false), problem = $state('');
  async function move(list: App[], reload: () => Promise<void>) {
    moving = true; problem = '';
    try {
      for (const { id, name, icon, platforms, location_detail, shares_accounts } of list) await api('PUT', `/apps/${id}`, { name, icon, platforms, location_detail, shares_accounts, dev: true });
      note(list.length === 1 ? 'Moved to development apps' : `Moved ${list.length} apps to development apps`);
    } catch (e) { problem = message(e); }
    await reload(); moving = false; // some may have moved before one failed
  }
</script>

<Settings section="apps" title="Apps" lead="Every app has its own numbers, controls and keys.">
  {#snippet actions({ owner })}{#if owner}<a class="button main" href="/add/"><Icon name="plus" />Add app</a>{/if}{/snippet}
  {#snippet children({ every: apps, owner, reload })}
    <Overdue />
    {#if apps.length}
      {const live = $derived(apps.filter(a => !a.dev))}
      {const dev = $derived(apps.filter(a => a.dev))}
      {const misfiled = $derived(live.filter(a => a.role !== 'viewer' && looksDev(a.name)))}
      {#if misfiled.length}<div class="notice"><Icon name="warn" /><p>{misfiled.map(a => `“${a.name}”`).join(', ')} {misfiled.length === 1 ? 'is named like a development app, but counts as a live app' : 'are named like development apps, but count as live apps'}. After the move, “All apps” leaves {misfiled.length === 1 ? 'its' : 'their'} people out. Nothing is deleted, and you can change it back in the settings of the app.</p><button type="button" class="button" disabled={moving} onclick={() => move(misfiled, reload)}>Move to development apps</button></div>{/if}
      {#if problem}<p class="bad" role="alert">{problem}</p>{/if}
      {#if live.length}{@render rows(live)}{/if}
      {#if dev.length}<header><h2>Development apps</h2><p class="soft small">For emulators and local builds. Never counted with the apps above.</p></header>{@render rows(dev)}{/if}
      {#snippet rows(list: typeof apps)}
      <ul class="card rows">{#each list as a (a.id)}
      <li class="app-row">
        <Mark app={a} />
        <div><h2>{a.name}</h2><div class="meta"><Icons on={a.platforms} /><span>{a.people === null ? 'Numbers are not available now' : a.connected.length ? `${number(a.people)} ${a.people === 1 ? 'person' : 'people'} in 30 days` : 'Not connected yet'}</span><span>{a.time_zone}</span></div></div>
        <div class="actions">{#if !a.connected.length && a.people !== null}<a class="button" href="/add/?connect={a.id}">Connect</a>{/if}<a class="button" href="/settings/app/?id={a.id}">{a.role === 'viewer' ? 'Show' : 'Settings'}<span class="sr"> of {a.name}</span></a>{#if owner}<button type="button" class="button quiet danger" onclick={() => deleteApp(a, confirm, reload)}>Delete<span class="sr"> {a.name}</span></button>{/if}</div>
      </li>{/each}</ul>
      {/snippet}
    {:else}<Blank icon="apps" title="No apps yet" text={owner ? 'One app can run on the web, on desktop and on Android. Add it once.' : 'An owner has to add an app, or give you access to one.'}>{#if owner}<a class="button main" href="/add/">Add app</a>{/if}</Blank>{/if}
  {/snippet}
</Settings>
<Confirm bind:this={confirm!} />
