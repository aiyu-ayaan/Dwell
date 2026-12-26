<!-- Which Android builds are this app: package and signing certificate, and whether only they are accepted. -->
<script lang="ts">
  import { onMount } from 'svelte';
  import { api, message, type App, type Build } from '../lib/api';
  import { note } from '../lib/toast.svelte';
  import { when } from '../lib/words';
  import Icon from './Icon.svelte';
  let { app }: { app: App } = $props();
  let builds = $state<Build[]>(), only = $state(false), name = $state(''), hash = $state(''), error = $state(''), problem = $state(''), busy = $state(false);
  const path = $derived(`/apps/${app.id}/android-builds`), mayChange = $derived(app.role !== 'viewer');
  const allowed = $derived(builds?.filter(b => b.allowed) ?? []), unknown = $derived(builds?.filter(b => !b.allowed) ?? []);
  const short = (b: Build) => `${b.sha256.slice(0, 8)}…${b.sha256.slice(-8)}`;
  // All of it where somebody decides whether to trust it.

  async function load() { try { ({ builds, only_listed: only } = await api<{ only_listed: boolean; builds: Build[] }>('GET', path)); error = ''; } catch (e) { error = message(e); } }
  onMount(() => { load(); const t = setInterval(() => { if (!document.hidden) load(); }, 10_000); return () => clearInterval(t); });
  async function allow(b: Pick<Build, 'package' | 'sha256'>) { await api('POST', path, { package: b.package, sha256: b.sha256 }); await load(); note('On your list'); }
  const pick = (b: Build) => allow(b).catch(e => (error = message(e)));
  async function require(on: boolean) {
    try { await api('PUT', path, { only_listed: on }); await load(); note(on ? 'Unknown builds are blocked. It works in about 10 seconds' : 'Every build is counted again'); } catch (e) { error = message(e); await load(); }
  }
  async function add(e: SubmitEvent) {
    e.preventDefault(); busy = true; problem = '';
    try { await allow({ package: name, sha256: hash }); name = hash = ''; } catch (e) { problem = message(e); }
    busy = false;
  }
  async function remove(b: Build) { try { await api('DELETE', `${path}/${b.package}/${b.sha256}`); await load(); note('Removed'); } catch (e) { error = message(e); } }
</script>

<label class="choice"><input type="checkbox" checked={only} disabled={!mayChange || !builds} onchange={e => require(e.currentTarget.checked)} /><span><strong>Accept only the builds on this list</strong><small>The phone's hardware proves which build sends, so a changed copy or a script is refused. Needs an app release with the newest library. Emulators, unlocked phones and most phones before Android 8 are then not counted. Web and desktop cannot be checked.</small></span></label>
{#if error}<p class="bad" role="alert">{error}</p>{/if}
{#if builds}
  {#if only && !allowed.length}<div class="notice"><Icon name="warn" /><p>Your list is empty, so no Android build is counted.</p></div>{/if}
  {#if unknown.length}<div class="notice"><Icon name="warn" /><p>{unknown.length === 1 ? 'A build that is not on your list was blocked.' : `${unknown.length} builds that are not on your list were blocked.`}</p></div>{/if}
  {#if builds.length}<ul class="rows">{#each [...unknown, ...allowed] as b (`${b.package} ${b.sha256}`)}<li class="line"><div><strong>{b.package}</strong><br /><span class="soft" title={b.sha256}>{b.allowed ? 'On your list' : 'Not on your list'}. <code class="wrap">{b.allowed ? short(b) : b.sha256}</code>. {b.last_seen ? `Seen ${when(b.last_seen)}` : 'Not seen yet'}</span></div>
    {#if mayChange}<div class="actions">{#if !b.allowed}<button type="button" class="button" onclick={() => pick(b)} aria-label="Allow {b.package} {short(b)}">Allow</button>{/if}<button type="button" class="button danger" onclick={() => remove(b)} aria-label="Remove {b.package} {short(b)}">Remove</button></div>{/if}</li>{/each}</ul>{/if}
{/if}
{#if mayChange}<details class="more"><summary>Add a build by hand</summary>
  <form method="post" onsubmit={add}>
    <div class="field"><label for="build-package">Package name</label><input id="build-package" bind:value={name} required autocomplete="off" autocapitalize="off" spellcheck="false" placeholder="com.example.app" /></div>
    <div class="field"><label for="build-hash">SHA-256 of the signing certificate</label><input id="build-hash" bind:value={hash} required autocomplete="off" spellcheck="false" aria-describedby="build-help" aria-invalid={!!problem || undefined} />
      <small id="build-help">For test builds run ./gradlew signingReport. For Google Play copy the app signing certificate from Play Console, not the upload key.</small></div>
    <p class="bad" role="alert" hidden={!problem}>{problem}</p>
    <div><button class="button" disabled={busy}>Add build</button></div>
  </form></details>{/if}

<style>
  .wrap { overflow-wrap: anywhere; }
</style>
