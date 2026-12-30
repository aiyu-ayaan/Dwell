<script lang="ts">
  import { onMount } from 'svelte';
  import { api, message, type App, type Detail } from '../lib/api';
  import { deleteApp } from '../lib/delete';
  import { note } from '../lib/toast.svelte';
  import { unsaved } from '../lib/live.svelte';
  import { PLATFORM, PLATFORMS, when } from '../lib/words';
  import type { Context } from './Shell.svelte';
  import Confirm from './Confirm.svelte';
  import Icon from './Icon.svelte';
  import IconInput from './IconInput.svelte';
  import Secret from './Secret.svelte';
  import AndroidBuilds from './AndroidBuilds.svelte';
  import { download } from '../lib/csv';
  import Privacy from './Privacy.svelte';
  import SignIns from './SignIns.svelte';
  let { edited, owner, reload }: Context & { edited: App } = $props();
  type Key = { key: string; created_at: string };
  const DETAILS: { id: Detail; name: string; text: string }[] = [
    { id: 'city', name: 'City', text: 'For example near Hamburg, Germany. The most personal choice.' }, { id: 'region', name: 'Region', text: 'For example Bavaria, Germany.' },
    { id: 'country', name: 'Country', text: 'For example Germany.' }, { id: 'off', name: 'Nothing', text: 'Places and rules for countries do not work for this app.' }];
  const start = () => ({ name: edited.name, icon: edited.icon, platforms: [...edited.platforms], location_detail: edited.location_detail, shares_accounts: edited.shares_accounts, dev: edited.dev });
  let form = $state(start()), keys = $state<Key[]>(), error = $state(''), problem = $state(''), busy = $state(false), confirm: Confirm;
  const mayChange = $derived(edited.role !== 'viewer'), dirty = $derived(JSON.stringify(form) !== JSON.stringify(start()));

  $effect(() => { unsaved.text = dirty ? 'Save or discard your change first' : ''; return () => { unsaved.text = ''; }; });
  async function load() { try { keys = await api<Key[]>('GET', `/apps/${edited.id}/keys`); error = ''; } catch (e) { error = message(e); } }
  onMount(load);
  async function save(e: SubmitEvent) {
    e.preventDefault(); busy = true; problem = '';
    try { await api('PUT', `/apps/${edited.id}`, { ...form, name: form.name.trim() }); await reload(); form = start(); note('Saved'); } catch (e) { problem = message(e); }
    busy = false;
  }
  async function file() { try { download('dwell-services.json', JSON.stringify(await api('GET', `/apps/${edited.id}/connect-file`), null, 2), 'application/json'); error = ''; } catch (e) { error = message(e); } }
  async function add() { try { await api('POST', `/apps/${edited.id}/keys`); await load(); note('New key made. It works in about 10 seconds'); } catch (e) { error = message(e); } }
  const revoke = (k: Key) => confirm.show({ title: 'Switch this key off?', type: k.key.slice(-6), yes: 'Switch this key off', text: `Every installed version of ${edited.name} with the key that ends in ${k.key.slice(-6)} stops sending and gets no more changes to controls, until it gets an update with another key.`, act: async () => { await api('DELETE', `/apps/${edited.id}/keys/${k.key}`); await load(); note('The key is off'); } });
</script>

<form method="post" class="stack" onsubmit={save}>
  <fieldset class="stack" disabled={!mayChange || busy}>
    <section class="card"><header><h2>Name and icon</h2></header>
      <IconInput bind:value={form.icon} name={form.name} tone={edited.tone} />
      <div class="field"><label for="name">Name</label><input id="name" bind:value={form.name} required maxlength="100" autocomplete="off" /></div>
      <div class="field"><span class="label">Time zone</span><span>{edited.time_zone}</span><small>A day in reports starts and ends here. It stays, because every saved event already belongs to a day.</small></div></section>
    <section class="card"><header><h2>Development</h2></header>
      <label class="choice"><input type="checkbox" bind:checked={form.dev} /><span><strong>This is a development app</strong><small>For emulators and local builds. It is shown only under “Development apps”, and its numbers are never counted with your live apps. What it has collected stays. People who were already counted as one across apps stay so.</small></span></label></section>
    <section class="card"><header><h2>Where does it run?</h2><p class="soft small">You can add more, but take none away, because their numbers belong to it.</p></header>
      <div class="choices">{#each PLATFORMS as p (p)}<label class="choice"><input type="checkbox" value={p} bind:group={form.platforms} disabled={edited.platforms.includes(p)} /><Icon name={p} />{PLATFORM[p]}</label>{/each}</div></section>
    <section class="card"><header><h2>How exactly may Dwell save the place?</h2><p class="soft small">Dwell looks the place up from the internet address and never saves the address. This counts for what arrives from now on.</p></header>
      <fieldset><legend class="sr">How exactly may Dwell save the place?</legend><div class="choices two-wide">{#each DETAILS as d (d.id)}<label class="choice"><input type="radio" name="detail" value={d.id} bind:group={form.location_detail} /><span><strong>{d.name}</strong><small>{d.text}</small></span></label>{/each}</div></fieldset></section>
    <section class="card"><header><h2>How do people sign in?</h2></header>
      <label class="choice"><input type="checkbox" bind:checked={form.shares_accounts} /><span><strong>With the same account as in your other apps</strong><small>Someone who signs in to several of these apps then counts as one person in “All apps”. It counts for people who sign in from now on.</small></span></label></section>
  </fieldset>
  {#if problem}<p class="bad" role="alert">{problem}</p>{/if}
  {#if dirty}<div class="savebar"><strong>Not saved yet</strong><div class="actions"><button type="button" class="button" onclick={() => { form = start(); problem = ''; }}>Discard</button><button class="button main" disabled={busy}>Save</button></div></div>{/if}
</form>
<section class="card"><header class="line"><div><h2>Keys</h2><p class="soft small">A key is inside the app. It can send numbers and feedback, and never read them.</p></div>{#if mayChange}<button class="button" onclick={add}>Make another key</button>{/if}</header>
  {#if error}<p class="bad" role="alert">{error}</p>{/if}
  {#if keys}<ul class="rows">{#each keys as k (k.key)}<li><Secret label="Made {when(k.created_at)}" value={k.key} />{#if mayChange}<button class="button danger" onclick={() => revoke(k)}>Switch off</button>{/if}</li>{:else}<li class="soft">No key. This app cannot send anything.</li>{/each}</ul>{/if}
  {#if keys?.length}<div class="actions"><button type="button" class="button" onclick={file}>Download dwell-services.json</button></div>{/if}
  <footer><a href="/add/?connect={edited.id}">Instructions for your developer</a></footer></section>
{#if edited.platforms.includes('android')}<section class="card"><header><h2>Android builds</h2></header><AndroidBuilds app={edited} /></section>{/if}
<SignIns app={edited} {reload} />
<Privacy app={edited} />
{#if owner}<section class="card danger-zone"><header><h2>Delete this app</h2></header><div class="line"><p class="soft">All its numbers, feedback and controls are deleted for the whole team. It cannot be undone.</p><button class="button danger" onclick={() => deleteApp(edited, confirm, () => location.assign('/settings/'))}>Delete {edited.name}</button></div></section>{/if}
<Confirm bind:this={confirm!} />
