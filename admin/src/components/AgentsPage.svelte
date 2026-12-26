<!-- The tokens with which AI agents reach /mcp as this person. -->
<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { api, message, type Agent } from '../lib/api';
  import { CLIENTS } from '../lib/agents';
  import { note } from '../lib/toast.svelte';
  import { when } from '../lib/words';
  import Confirm from './Confirm.svelte';
  import Secret from './Secret.svelte';
  import type { Context } from './Shell.svelte';
  let { me }: Context = $props();
  let agents = $state<Agent[]>(), name = $state(''), change = $state(false), error = $state(''), problem = $state(''), busy = $state(false), confirm: Confirm;
  let made = $state<{ name: string; token: string }>(), shown = $state<HTMLElement>();
  const address = `${location.origin}/mcp`;
  let chosen = $state('claude');
  const client = $derived(CLIENTS.find(c => c.id === chosen) ?? CLIENTS[0]!);
  const viewer = $derived(me.member.role === 'viewer' || (!me.member.role && Object.values(me.member.apps).every(r => r === 'viewer')));

  async function load() { try { agents = await api('GET', '/me/agents'); error = ''; } catch (e) { error = message(e); } }
  onMount(load);
  async function add(e: SubmitEvent) {
    e.preventDefault(); busy = true; problem = '';
    try {
      const { token } = await api<{ token: string }>('POST', '/me/agents', { name, can_change: change });
      made = { name: name.trim(), token }; name = ''; change = false;
      await load(); await tick(); shown?.focus();
    } catch (e) { problem = message(e); }
    busy = false;
  }
  const remove = (a: Agent) => confirm.show({ title: `Remove ${a.name}?`, text: 'It loses access at once. To connect it again, make a new token.', yes: 'Remove', act: async () => { await api('DELETE', `/me/agents/${a.id}`); await load(); note('Removed'); } });
</script>

{#if error}<p class="bad" role="alert">{error}</p>{/if}
{#if made}<section class="card made" tabindex="-1" bind:this={shown} aria-labelledby="made-title"><header class="line"><h2 id="made-title">Connect {made.name}</h2><button type="button" class="button" onclick={() => (made = undefined)}>I have copied it</button></header>
  <p>The token is shown only now.</p>
  <div class="field"><label for="agent-client">Which agent?</label><select id="agent-client" bind:value={chosen} aria-describedby="agent-client-hint">{#each CLIENTS as c (c.id)}<option value={c.id}>{c.name}</option>{/each}</select><small id="agent-client-hint">{client.where}</small></div>
  <Secret label="Setup for {client.name}" value={client.setup(address, made.token)} />
  <Secret label="Token" value={made.token} /></section>{/if}
{#if agents}
  <section class="card"><header><h2>Your agents</h2></header>
    {#if agents.length}<ul class="rows">{#each agents as a (a.id)}<li class="line"><div><strong>{a.name}</strong><br /><span class="soft">{a.can_change ? 'Can look and change' : 'Can only look'}. {a.last_used ? `Last used ${when(a.last_used)}` : 'Never used'}. Added {when(a.created_at)}</span></div>
      <div class="actions"><button type="button" class="button danger" onclick={() => remove(a)} aria-label="Remove {a.name}">Remove</button></div></li>{/each}</ul>
    {:else}<p class="soft">No agent can reach Dwell as you. Add one below.</p>{/if}</section>
  <section class="card"><header><h2>Add an agent</h2></header>
    <form method="post" onsubmit={add}>
      <div class="field"><label for="agent-name">Name</label><input id="agent-name" bind:value={name} required maxlength="60" autocomplete="off" aria-describedby="agent-name-hint" aria-invalid={!!problem || undefined} /><small id="agent-name-hint">So you know it again, for example “Claude on my laptop”.</small></div>
      <fieldset class="field"><legend>What may it do?</legend>
        <label class="choice"><input type="radio" value={false} bind:group={change} /><span><strong>Only look</strong><small>Reports, events, controls, feedback and how to add Dwell to an app.</small></span></label>
        <label class="choice"><input type="radio" value={true} bind:group={change} /><span><strong>Look and change</strong><small>{viewer ? 'Your role only lets you look, so this agent can only look too.' : 'Also make apps, change controls, which reaches apps at once, describe events and mark feedback.'}</small></span></label></fieldset>
      <p class="bad" role="alert" hidden={!problem}>{problem}</p>
      <div><button class="button main" disabled={busy}>Make a token</button></div>
    </form></section>
  <section class="card"><header><h2>What an agent never gets</h2></header>
    <p class="soft">An agent has at most your rights. It cannot open single people’s data, or change the team, sign-in or privacy settings, make more keys or delete apps. What it reads, also what people wrote as feedback, goes to the company that runs the agent. Changing your password or two-step sign-in removes all your agents.</p></section>
{/if}
<Confirm bind:this={confirm!} />
