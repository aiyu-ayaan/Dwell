<!-- The login service that an app uses anyway. Dwell reads its public keys, so the company's own server needs no change. -->
<script lang="ts">
  import { onMount } from 'svelte';
  import { api, message, type App } from '../lib/api';
  import { fromLogin, loginCode, LOGINS, toLogin, type Login, type LoginKind } from '../lib/login';
  import { copy, note } from '../lib/toast.svelte';
  import { when } from '../lib/words';
  import Confirm from './Confirm.svelte';
  import Icon from './Icon.svelte';
  let { app, reload }: { app: App; reload: () => Promise<void> } = $props();
  type Saved = Login & { keys_at: string; unreachable: boolean };
  let saved = $state<Saved | null>(null), editing = $state(false), kind = $state<LoginKind>('firebase'), values = $state<Record<string, string>>({}), token = $state('');
  let error = $state(''), problem = $state(''), good = $state(''), busy = $state(false), confirm: Confirm;
  const path = $derived(`/apps/${app.id}/login`), mayChange = $derived(app.role !== 'viewer');

  async function load() { try { saved = await api<Saved | null>('GET', path); error = ''; } catch (e) { error = message(e); } }
  onMount(load);
  function edit() { kind = saved?.kind ?? 'firebase'; values = saved ? fromLogin(saved) : {}; token = problem = good = ''; editing = true; }
  async function work(act: () => Promise<unknown>) { busy = true; problem = good = ''; try { await act(); } catch (e) { problem = message(e); } busy = false; }
  const test = () => work(async () => {
    const found = await api<{ keys: number; token: { user?: string; problem?: string } | null }>('POST', `${path}/test`, { ...toLogin(kind, values), token });
    if (found.token?.problem) problem = `The service answers, but this token does not work. ${found.token.problem}.`;
    else good = found.token ? `It works. This token belongs to the person ${found.token.user}.` : 'The service answers, and its keys can be read.';
  });
  const save = (e: SubmitEvent) => { e.preventDefault(); return work(async () => { await api('PUT', path, toLogin(kind, values)); editing = false; token = ''; await Promise.all([load(), reload()]); note('Saved. It works in about 10 seconds'); }); };
  const off = () => confirm.show({ title: 'Switch off the login service?', yes: 'Switch off', undo: true, text: `Dwell no longer accepts sign-ins from it for ${app.name}. People who are already recognised stay as they are.`, act: async () => { await api('DELETE', path); editing = false; await Promise.all([load(), reload()]); note('Switched off'); } });
</script>

<section class="card"><header class="line"><div><h2>Login service</h2><p class="soft small">The best way if {app.name} uses Firebase, Auth0, Keycloak or a similar service. Your own server needs no change.</p></div>
    <span class={['with', saved ? 'good' : 'soft']}><Icon name={saved ? 'check' : 'off'} />{saved ? 'On' : 'Off'}</span></header>
  {#if error}<p class="bad" role="alert">{error}</p>{/if}
  {#if saved && !editing}<div><strong>{LOGINS[saved.kind].name}</strong>{#each LOGINS[saved.kind].fields as f (f.id)}<p class="small letter"><span class="soft">{f.label}:</span> {fromLogin(saved)[f.id]}</p>{/each}</div>
    {#if saved.unreachable}<div class="notice"><Icon name="warn" /><p>The service has not answered since {when(saved.keys_at)}. Sign-ins still work with its last keys.</p></div>{/if}{/if}
  {#if mayChange && !editing && !error}<div class="actions">{#if saved}<button type="button" class="button" onclick={edit}>Change or test</button><button type="button" class="button danger" onclick={off}>Switch off</button>{:else}<button type="button" class="button main" onclick={edit}>Choose a login service</button>{/if}</div>{/if}
  {#if editing}<form method="post" onsubmit={save}>
    <div class="field"><label for="login-kind">Service</label><select id="login-kind" bind:value={kind} onchange={() => { problem = good = ''; }}>{#each Object.entries(LOGINS) as [id, l] (id)}<option value={id}>{l.name}</option>{/each}</select><small>{LOGINS[kind].where}</small></div>
    {#each LOGINS[kind].fields as f (f.id)}<div class="field"><label for="login-{f.id}">{f.label}</label><input id="login-{f.id}" bind:value={values[f.id]} required placeholder={f.example} autocomplete="off" autocapitalize="off" spellcheck="false" aria-describedby={f.help ? `login-${f.id}-help` : undefined} />{#if f.help}<small id="login-{f.id}-help">{f.help}</small>{/if}</div>{/each}
    <div class="field"><label for="login-token">Token to try (optional)</label><textarea id="login-token" bind:value={token} rows="3" autocomplete="off" autocapitalize="off" spellcheck="false" aria-describedby="login-token-help"></textarea><small id="login-token-help">Your developer can give you an ID token from the app. Test checks it and does not save it.</small></div>
    <p class="bad" role="alert" hidden={!problem}>{problem}</p><p class="good" role="status" hidden={!good}>{good}</p>
    {#if app.sign_in_key}<p class="soft small">{app.name} also has a key for your own server. Both have to use the same ID for a person, or somebody counts twice.</p>{/if}
    <div class="actions"><button class="button main" disabled={busy}>Save</button><button type="button" class="button" disabled={busy} onclick={e => { if (e.currentTarget.form!.reportValidity()) test(); }}>Test</button><button type="button" class="button" disabled={busy} onclick={() => (editing = false)}>Cancel</button></div>
  </form>{/if}
  {#if saved && !editing}<details class="more"><summary>For your developer</summary><!-- svelte-ignore a11y_no_noninteractive_tabindex --><pre tabindex="0">{loginCode(saved.kind)}</pre><div class="actions"><button type="button" class="button" onclick={() => copy(loginCode(saved!.kind))}>Copy</button></div></details>{/if}</section>
<Confirm bind:this={confirm!} />
