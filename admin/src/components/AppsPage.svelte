<script lang="ts">
  import { onMount } from 'svelte';
  import { api, message, type App, type Platform } from '../lib/api';
  import { PLATFORM, when } from '../lib/words';
  import { note } from '../lib/toast.svelte';
  import type { Context } from './Shell.svelte';
  import Confirm from './Confirm.svelte';
  import Secret from './Secret.svelte';
  let { apps, owner, reload }: Context = $props();
  type Key = { key: string; created_at: string };
  let keys = $state<Record<number, Key[]>>({}), error = $state(''), confirm: Confirm;
  let name = $state(''), platforms = $state<Platform[]>([]), zone = $state('UTC'), problem = $state(''), busy = $state(false), nameField = $state<HTMLInputElement>();

  onMount(() => { zone = Intl.DateTimeFormat().resolvedOptions().timeZone; if (location.hash === '#new') nameField?.focus(); });
  async function show(app: App) { try { keys[app.id] = await api<Key[]>('GET', `/apps/${app.id}/keys`); error = ''; } catch (e) { error = message(e); } }
  async function add(app: App) { try { await api('POST', `/apps/${app.id}/keys`); await show(app); note('New key made. It works in about 10 seconds'); } catch (e) { error = message(e); } }
  const revoke = (app: App, key: string) => confirm.show({ title: 'Switch this key off?', text: `Every installed version of ${app.name} with this key stops sending until it gets an update with another key.`, yes: 'Switch off', act: async () => { await api('DELETE', `/apps/${app.id}/keys/${key}`); await show(app); } });
  async function create(e: SubmitEvent) {
    e.preventDefault(); if (!platforms.length) { problem = 'Choose at least one kind of device.'; return; }
    busy = true; problem = '';
    try { const made = await api<{ id: number; key: string }>('POST', '/apps', { name, platforms, time_zone: zone }); await reload(); keys[made.id] = [{ key: made.key, created_at: new Date().toISOString() }]; note(`${name} added`); name = ''; platforms = []; } catch (e) { problem = message(e); }
    busy = false;
  }
</script>

{#if error}<p class="bad" role="alert">{error}</p>{/if}
{#each apps as app (app.id)}
  <section class="card"><header class="line"><div><h2>{app.name}</h2><p class="soft">{app.platforms.map(p => PLATFORM[p]).join(', ')}</p></div>
      <div class="actions"><a class="button" href="/?app={app.id}">Open</a>{#if !keys[app.id]}<button class="button" onclick={() => show(app)}>Show keys</button>{/if}</div></header>
    {#if keys[app.id]}
      <p class="soft">Give a key and the address <code>{location.origin}</code> to your developer. Keys are public. They can send numbers and feedback and never read them. The format is in <code>contract/README.md</code>.</p>
      <ul class="rows">{#each keys[app.id] as k (k.key)}<li><Secret label="Made {when(k.created_at)}" value={k.key} />{#if app.role !== 'viewer'}<button class="button danger" onclick={() => revoke(app, k.key)}>Switch off</button>{/if}</li>{:else}<li class="soft">No key. This app cannot send anything.</li>{/each}</ul>
      {#if app.role !== 'viewer'}<div><button class="button" onclick={() => add(app)}>Make another key</button></div>{/if}
    {/if}</section>
{/each}
{#if owner}
  <section class="card" id="new"><header><h2>Add an app</h2><p class="soft">One app can run on the web, on desktop and on Android. Add it once.</p></header>
    <form method="post" onsubmit={create}>
      <div class="field"><label for="app-name">What is it called?</label><input id="app-name" bind:this={nameField} bind:value={name} required maxlength="100" autocomplete="off" /></div>
      <fieldset class="field"><legend>Where does it run?</legend><div class="checks">{#each Object.entries(PLATFORM) as [id, text] (id)}<label><input type="checkbox" value={id} bind:group={platforms} />{text}</label>{/each}</div></fieldset>
      <div class="field"><label for="app-zone">Time zone</label><input id="app-zone" bind:value={zone} required list="zones" autocomplete="off" aria-describedby="zone-help" /><datalist id="zones">{#each Intl.supportedValuesOf('timeZone') as z (z)}<option value={z}></option>{/each}</datalist><small id="zone-help">A day in reports starts and ends here. It cannot be changed later.</small></div>
      <p class="bad" role="alert" hidden={!problem}>{problem}</p>
      <div><button class="button main" disabled={busy}>Add app</button></div>
    </form></section>
{:else if !apps.length}<section class="blank"><h2>No apps yet</h2><p class="soft">An owner has to add an app, or give you access to one.</p></section>{/if}
<Confirm bind:this={confirm!} />
