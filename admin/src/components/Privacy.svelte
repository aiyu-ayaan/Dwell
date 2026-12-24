<!-- What Dwell may remember about a device, what people said, and the key with which the company exports and deletes people. -->
<script lang="ts">
  import { api, message, type App, type Privacy } from '../lib/api';
  import { copy, note } from '../lib/toast.svelte';
  import { number } from '../lib/words';
  import Confirm from './Confirm.svelte';
  import Icon from './Icon.svelte';
  import Load from './Load.svelte';
  import Secret from './Secret.svelte';
  let { app }: { app: App } = $props();
  let key = $state(''), error = $state(''), confirm: Confirm;
  const path = $derived(`/apps/${app.id}`), mayChange = $derived(app.role !== 'viewer');
  const WHAT: Record<string, string> = { analytics: 'Being counted', promotions: 'Messages about offers and news' };
  type Again = () => Promise<void>;

  const anonymous = (load: Again) => confirm.show({ title: 'Forget devices after each visit?', yes: 'Forget devices', text: `From now on every visit to ${app.name} counts as somebody new. Reports can no longer say who came back, nobody is recognised by signing in, and new visits belong to nobody who could be deleted. What is saved already stays.`, act: async () => { await api('PUT', `${path}/privacy`, { anonymous: true }); await load(); note('Saved. It counts in about 10 seconds'); } });
  async function devices(load: Again) { try { await api('PUT', `${path}/privacy`, { anonymous: false }); await load(); error = ''; note('Saved. It counts in about 10 seconds'); } catch (e) { error = message(e); } }
  async function make(load: Again) { key = (await api<{ key: string }>('POST', `${path}/server-key`)).key; error = ''; await load(); note('New key made'); }
  const first = (load: Again) => make(load).catch(e => (error = message(e)));
  const replace = (load: Again) => confirm.show({ title: 'Replace the key?', yes: 'Replace the key', text: `Your server cannot download or delete people of ${app.name} until it has the new key.`, act: () => make(load) });
  const off = (load: Again) => confirm.show({ title: 'Switch the key off?', yes: 'Switch off', text: `Your server can no longer download or delete people of ${app.name}. Your team still can, on the page of each person.`, act: async () => { await api('DELETE', `${path}/server-key`); key = ''; await load(); note('Switched off'); } });
  const code = $derived(`// On your server only. This key opens the data of every user of ${app.name}, so it never goes into an app or a website.
const url = '${location.origin}/v1/people?user=' + encodeURIComponent(user.id);
const headers = { authorization: 'Bearer ' + process.env.DWELL_SERVER_KEY };

const everything = await (await fetch(url, { headers })).json(); // 404: Dwell does not know this user
await fetch(url, { method: 'DELETE', headers });                 // 204: deleted. Safe to repeat

// user.id is the same ID as "sub" in the token for sign-ins. Do this when somebody deletes their account.
// Try again after 429 and 503, with the seconds in Retry-After.`);
</script>

<Load path="{path}/privacy" every={0} small>{#snippet children(data: Privacy, load: Again)}
  {#if error}<p class="bad" role="alert">{error}</p>{/if}
  <section class="card" id="privacy"><header class="line"><div><h2>What may Dwell remember?</h2><p class="soft small">{data.anonymous ? 'Only the visit. When it ends, Dwell no longer knows the device.' : 'The device, by a random number, so that you see who comes back. A person only after signing in.'}</p></div>
      {#if mayChange}{#if data.anonymous}<button type="button" class="button" onclick={() => devices(load)}>Remember devices again</button>{:else}<button type="button" class="button" onclick={() => anonymous(load)}>Forget devices after each visit</button>{/if}{/if}</header>
    <h3>What people said</h3>
    <ul class="rows">{#each data.consent as c (c.purpose)}<li class="line"><span>{WHAT[c.purpose] ?? c.purpose}</span><span class="soft">{c.agreed + c.refused ? `${number(c.agreed)} yes, ${number(c.refused)} no` : 'No answers yet'}</span></li>{/each}</ul>
    <p class="soft small">Devices, not people. The libraries save nothing before somebody says yes. A no on one device counts on all devices where that person signed in.</p></section>
  <section class="card" id="server-key"><header class="line"><div><h2>Download and delete from your server</h2><p class="soft small">When somebody deletes their account with you, your server can delete them here too.</p></div>
      <span class={['with', data.server_key ? 'good' : 'soft']}><Icon name={data.server_key ? 'check' : 'off'} />{data.server_key ? 'On' : 'Off'}</span></header>
    {#if key}<Secret label="Secret key for your server. It is shown only now" value={key} /><div class="actions"><button type="button" class="button main" onclick={() => copy(`DWELL_SERVER_KEY=${key}\n\n${code}`)}>Copy key and instructions</button></div>{/if}
    {#if mayChange}<div class="actions">{#if data.server_key}<button type="button" class="button" onclick={() => replace(load)}>Replace the key</button><button type="button" class="button danger" onclick={() => off(load)}>Switch off</button>{:else}<button type="button" class="button main" onclick={() => first(load)}>Switch on</button>{/if}</div>{/if}
    <details class="more"><summary>For your developer</summary><pre>{code}</pre></details></section>
{/snippet}</Load>
<Confirm bind:this={confirm!} />
