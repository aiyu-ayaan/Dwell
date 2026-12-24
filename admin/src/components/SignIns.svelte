<!-- How an app says who signed in, so that one person on several devices counts once: with its login service, or with a key on the company's server. -->
<script lang="ts">
  import { onMount } from 'svelte';
  import { api, message, type App } from '../lib/api';
  import { copy, note } from '../lib/toast.svelte';
  import Confirm from './Confirm.svelte';
  import Icon from './Icon.svelte';
  import LoginService from './LoginService.svelte';
  import Secret from './Secret.svelte';
  let { app, reload }: { app: App; reload: () => Promise<void> } = $props();
  let key = $state(''), error = $state(''), here: HTMLElement, confirm: Confirm;
  // The browser looked for this place before it was loaded.
  onMount(() => { if (location.hash === '#sign-in') here.scrollIntoView(); });
  const path = $derived(`/apps/${app.id}/sign-in-key`), mayChange = $derived(app.role !== 'viewer');
  async function make() { const made = await api<{ key: string }>('POST', path); key = made.key; error = ''; await reload(); note('New key made. It works in about 10 seconds'); }
  const first = () => make().catch(e => (error = message(e)));
  const replace = () => confirm.show({ title: 'Replace the key?', yes: 'Replace the key', text: `Nobody new is recognised until the server of ${app.name} has the new key. People who are already recognised stay as they are.`, act: make });
  const off = () => confirm.show({ title: 'Switch off the key?', yes: 'Switch off', text: 'Tokens that your server makes are no longer accepted. People who are already recognised stay as they are.', act: async () => { await api('DELETE', path); key = ''; await reload(); note('Switched off'); } });
  const code = $derived(`// 1. On your server, after somebody signed in (Node, any library for JWT works). The key never goes into the app.
import { createHmac } from 'node:crypto';
const part = (o) => Buffer.from(JSON.stringify(o)).toString('base64url');
const signed = part({ alg: 'HS256', typ: 'JWT' }) + '.' + part({ sub: user.id, exp: Math.floor(Date.now() / 1000) + 3600 });
const token = signed + '.' + createHmac('sha256', process.env.DWELL_SIGN_IN_KEY).update(signed).digest('base64url');

// 2. In the app, with the token from your server: after a sign-in, and again after the person agrees to be counted.
dwell.identify(token);      // Rust: dwell.identify(token);   Android: Dwell.identify(token)

// 3. When somebody signs out. Otherwise two people on one computer become one.
dwell.reset();              // Rust: dwell.reset();           Android: Dwell.reset()

// Without a library: POST ${location.origin}/v1/identify, see https://github.com/aiyu-ayaan/Dwell/blob/master/contract/README.md
// Use a number as user.id, not a name or an email address.`);
</script>

<header id="sign-in" bind:this={here!}><h2>One person, several devices</h2><p class="soft small">Dwell never guesses. It joins devices when somebody signs in to {app.name} on each of them. Choose one of two ways for the app to say who that is.</p></header>
<LoginService {app} {reload} />
<section class="card"><header class="line"><div><h2>Key for your own server</h2><p class="soft small">If your server signs people in itself, it says with this key who they are.</p></div>
    <span class={['with', app.sign_in_key ? 'good' : 'soft']}><Icon name={app.sign_in_key ? 'check' : 'off'} />{app.sign_in_key ? 'On' : 'Off'}</span></header>
  {#if error}<p class="bad" role="alert">{error}</p>{/if}
  {#if key}<Secret label="Key for your server. It is shown only now" value={key} /><div class="actions"><button type="button" class="button main" onclick={() => copy(`DWELL_SIGN_IN_KEY=${key}\n\n${code}`)}>Copy key and instructions</button></div>{/if}
  {#if mayChange}<div class="actions">{#if app.sign_in_key}<button type="button" class="button" onclick={replace}>Replace the key</button><button type="button" class="button danger" onclick={off}>Switch off</button>{:else}<button type="button" class="button" onclick={first}>Make a key</button>{/if}</div>{/if}
  <details class="more"><summary>For your developer</summary><pre>{code}</pre></details></section>
<Confirm bind:this={confirm!} />
