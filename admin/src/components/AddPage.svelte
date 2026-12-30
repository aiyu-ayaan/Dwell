<script lang="ts">
  import { onMount } from 'svelte';
  import { api, message, type Platform } from '../lib/api';
  import { PLATFORM, PLATFORMS } from '../lib/words';
  import type { Context } from './Shell.svelte';
  import Icon from './Icon.svelte';
  import IconInput from './IconInput.svelte';
  let { every: apps }: Context = $props();
  let name = $state(''), icon = $state<string | null>(null), platforms = $state<Platform[]>([]), zone = $state('UTC'), shared = $state(false), copy = $state(0), problem = $state(''), busy = $state(false), withDev = $state(false);
  let nameError = $state(''), platformError = $state(''), nameField = $state<HTMLInputElement>(), first = $state<HTMLInputElement[]>([]);
  onMount(() => { zone = Intl.DateTimeFormat().resolvedOptions().timeZone; });
  async function create(e: SubmitEvent) {
    e.preventDefault(); const n = name.trim();
    nameError = !n ? 'Enter a name.' : apps.some(a => a.name.toLowerCase() === n.toLowerCase()) ? 'Another app already has this name.'
      : withDev && apps.some(a => a.name.toLowerCase() === `${n} (dev)`.toLowerCase()) ? `An app called “${n} (dev)” already exists.` : '';
    platformError = platforms.length ? '' : 'Choose at least one.';
    if (nameError) return nameField?.focus(); if (platformError) return first[0]?.focus();
    busy = true; problem = '';
    try { const made = await api<{ id: number }>('POST', '/apps', { name: n, icon, platforms, time_zone: zone, shares_accounts: shared, copy_controls_from: copy || null, dev_app: withDev }); location.assign(`/add/?connect=${made.id}`); } catch (e) { problem = message(e); busy = false; }
  }
</script>

<form class="card narrow" method="post" onsubmit={create} novalidate>
  <div class="field"><label for="name">What is it called?</label><input id="name" bind:this={nameField} bind:value={name} maxlength="100" autocomplete="off" aria-describedby="name-error" aria-invalid={!!nameError} /><span class="bad small" id="name-error" role="alert">{nameError}</span></div>
  <IconInput bind:value={icon} {name} />
  <fieldset class="field" aria-describedby="platform-error"><legend>Where does it run?</legend><div class="choices">{#each PLATFORMS as p, i (p)}<label class="choice"><input bind:this={first[i]} type="checkbox" value={p} bind:group={platforms} /><Icon name={p} />{PLATFORM[p]}</label>{/each}</div><small>You can add more later.</small><span class="bad small" id="platform-error" role="alert">{platformError}</span></fieldset>
  <fieldset class="field"><legend>For your developers</legend>
    <label class="choice"><input type="checkbox" bind:checked={withDev} /><span><strong>Also make a development app</strong><small>A second app, “{name.trim() || 'Name'} (dev)”, with its own key and numbers, for emulators and local builds. Test data stays out of your real numbers.</small></span></label></fieldset>
  <fieldset class="field"><legend>How do people sign in?</legend>
    <label class="choice"><input type="radio" value={true} bind:group={shared} /><span><strong>Same account as your other apps</strong><small>Someone who uses several apps can then count as one person, when apps can tell Dwell who signed in. That is not built yet.</small></span></label>
    <label class="choice"><input type="radio" value={false} bind:group={shared} /><span><strong>A separate account, or no sign-in</strong><small>Dwell then cannot know who also uses your other apps.</small></span></label></fieldset>
  {#if apps.length}<div class="field"><label for="copy">Which controls should it start with?</label><select id="copy" bind:value={copy} aria-describedby="copy-help"><option value={0}>None, I add them later</option>{#each apps as a (a.id)}<option value={a.id}>The same as {a.name}</option>{/each}</select><small id="copy-help">Controls let you change an app without an update. After copying, each app keeps its own.</small></div>{/if}
  <div class="field"><label for="zone">Time zone</label><select id="zone" bind:value={zone} aria-describedby="zone-help">{#each [...new Set(['UTC', zone, ...Intl.supportedValuesOf('timeZone')])] as z (z)}<option value={z}>{z}</option>{/each}</select><small id="zone-help">A day in reports starts and ends here. It cannot be changed later.</small></div>
  <p class="bad" role="alert" hidden={!problem}>{problem}</p>
  <div class="actions"><button class="button main" disabled={busy}>Add app</button><a class="button" href="/settings/">Cancel</a></div>
</form>
