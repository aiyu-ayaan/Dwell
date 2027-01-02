<!-- Where the team hears about new feedback: Discord, ntfy or email. -->
<script lang="ts">
  import { onMount } from 'svelte';
  import { api, message, type Channel } from '../lib/api';
  import { note } from '../lib/toast.svelte';
  import { when } from '../lib/words';
  import Confirm from './Confirm.svelte';
  import type { Context } from './Shell.svelte';
  let { owner }: Context = $props();
  const KINDS: Record<Channel['kind'], { name: string; where: string }> = {
    discord: { name: 'Discord', where: 'In Discord, open the settings of a text channel, then Integrations, Webhooks, New webhook, and copy its address.' },
    ntfy: { name: 'ntfy', where: 'Messages on your phone or computer, from ntfy.sh or your own ntfy server.' },
    email: { name: 'Email', where: 'Through your own mail server (SMTP). Several pieces of feedback within 5 minutes come as one email.' },
  };
  let list = $state<Channel[]>(), error = $state(''), problem = $state(''), busy = $state(false), testing = $state(''), confirm: Confirm;
  let kind = $state<Channel['kind']>('discord'), name = $state('');
  let url = $state(''), server = $state('https://ntfy.sh'), topic = $state(''), token = $state('');
  let host = $state(''), port = $state(587), username = $state(''), password = $state(''), from = $state(''), to = $state('');

  async function load() { try { list = await api('GET', '/channels'); error = ''; } catch (e) { error = message(e); } }
  onMount(() => {
    if (!owner) return;
    void load();
    const timer = setInterval(() => { if (!document.hidden) void load(); }, 15_000);
    return () => clearInterval(timer);
  });

  async function add(e: SubmitEvent) {
    e.preventDefault(); busy = true; problem = '';
    const config = kind === 'discord' ? { url } : kind === 'ntfy' ? { server, topic, token } : { host, port, username, password, from, to: to.split(/[,\n]/) };
    try {
      await api('POST', '/channels', { name: name.trim() || KINDS[kind].name, config: { kind, ...config } });
      name = url = topic = token = host = username = password = from = to = '';
      note('Added. A test message was sent'); await load();
    } catch (e) { problem = message(e); }
    busy = false;
  }
  async function test(c: Channel) { testing = c.id; try { await api('POST', `/channels/${c.id}/test`); note('Test message sent'); } catch (e) { note(message(e)); } testing = ''; await load(); }
  async function pause(c: Channel) { try { await api('PUT', `/channels/${c.id}`, { paused: !c.paused }); note(c.paused ? 'It goes on' : 'Paused'); } catch (e) { note(message(e)); } await load(); }
  const remove = (c: Channel) => confirm.show({ title: `Remove ${c.name}?`, text: 'It hears nothing more, and its address and passwords are deleted from Dwell.', yes: 'Remove', act: async () => { await api('DELETE', `/channels/${c.id}`); await load(); note('Removed'); } });
  const last = (c: Channel) => c.paused ? 'Paused. What arrives now is not sent later' : c.sent_at ? `Last message ${when(c.sent_at)}` : 'No message yet';
</script>

{#if error}<p class="bad" role="alert">{error}</p>{/if}
{#if !owner}<p class="soft">Only owners can change notifications.</p>{:else}
  {#if list?.length}<section class="card"><header><h2>Who hears about new feedback</h2></header>
    <ul class="rows">{#each list as c (c.id)}<li class="line"><div><strong>{c.name}</strong><br /><span class="soft">{KINDS[c.kind].name}. {last(c)}</span>
      {#if c.error}<p class="bad">{c.error}. {c.waiting ? `${c.waiting} waiting. ` : ''}Dwell tries again for a day.</p>{/if}</div>
      <div class="actions"><button type="button" class="button" disabled={testing === c.id} onclick={() => test(c)} aria-label="Send a test to {c.name}">Send a test</button><button type="button" class="button" onclick={() => pause(c)} aria-label="{c.paused ? 'Go on with' : 'Pause'} {c.name}">{c.paused ? 'Go on' : 'Pause'}</button><button type="button" class="button danger" onclick={() => remove(c)} aria-label="Remove {c.name}">Remove</button></div></li>{/each}</ul></section>{/if}
  <section class="card"><header><h2>Add a channel</h2><p class="soft">It gets every new problem, idea and rating of your live apps, a few seconds after it arrives. Development apps stay quiet.</p></header>
    <form method="post" onsubmit={add}>
      <div class="field"><label for="channel-kind">Where to?</label><select id="channel-kind" bind:value={kind} onchange={() => (problem = '')} aria-describedby="channel-where">{#each Object.entries(KINDS) as [id, k] (id)}<option value={id}>{k.name}</option>{/each}</select><small id="channel-where">{KINDS[kind].where}</small></div>
      {#if kind === 'discord'}
        <div class="field"><label for="channel-url">Address of the webhook</label><input id="channel-url" type="password" bind:value={url} required autocomplete="off" placeholder="https://discord.com/api/webhooks/…" aria-describedby="channel-url-hint" /><small id="channel-url-hint">Whoever knows it can write in your channel, so it is stored encrypted and never shown again.</small></div>
      {:else if kind === 'ntfy'}
        <div class="field"><label for="channel-server">Server</label><input id="channel-server" type="url" bind:value={server} required /></div>
        <div class="field"><label for="channel-topic">Topic</label><input id="channel-topic" bind:value={topic} required maxlength="64" pattern="[A-Za-z0-9_\-]+" autocomplete="off" aria-describedby="channel-topic-hint" /><small id="channel-topic-hint">On ntfy.sh anybody who knows the topic can read it. Choose one that nobody can guess, or use a token.</small></div>
        <div class="field"><label for="channel-token">Access token</label><input id="channel-token" type="password" bind:value={token} autocomplete="off" aria-describedby="channel-token-hint" /><small id="channel-token-hint">Only if the topic is protected.</small></div>
      {:else}
        <div class="field"><label for="channel-host">Mail server</label><input id="channel-host" bind:value={host} required placeholder="smtp.example.com" autocomplete="off" /></div>
        <div class="field"><label for="channel-port">Port</label><select id="channel-port" bind:value={port} aria-describedby="channel-port-hint"><option value={587}>587, STARTTLS</option><option value={465}>465, TLS</option><option value={25}>25, STARTTLS</option></select><small id="channel-port-hint">Always encrypted. Most services use 587.</small></div>
        <div class="field"><label for="channel-user">User name</label><input id="channel-user" bind:value={username} autocomplete="off" /></div>
        <div class="field"><label for="channel-password">Password</label><input id="channel-password" type="password" bind:value={password} autocomplete="new-password" aria-describedby="channel-password-hint" /><small id="channel-password-hint">Stored encrypted and never shown again. Gmail needs an app password.</small></div>
        <div class="field"><label for="channel-from">From</label><input id="channel-from" bind:value={from} required placeholder="Dwell <dwell@example.com>" autocomplete="off" /></div>
        <div class="field"><label for="channel-to">To</label><input id="channel-to" bind:value={to} required placeholder="team@example.com, you@example.com" autocomplete="off" aria-describedby="channel-to-hint" /><small id="channel-to-hint">Put a comma between several addresses.</small></div>
      {/if}
      <div class="field"><label for="channel-name">Name</label><input id="channel-name" bind:value={name} maxlength="60" placeholder={KINDS[kind].name} autocomplete="off" aria-describedby="channel-name-hint" /><small id="channel-name-hint">So you know it again in this list.</small></div>
      <p class="bad" role="alert" hidden={!problem}>{problem}</p>
      <div><button class="button main" disabled={busy}>{busy ? 'Sending a test…' : 'Send a test and add'}</button></div>
    </form></section>
  <section class="card"><header><h2>What leaves Dwell</h2></header><p class="soft">The name of the app, the kind, the stars, what the person wrote, the platform and the version. Never who it was, their place or their device. Deleting feedback in Dwell does not delete messages that were already sent.</p></section>
{/if}
<Confirm bind:this={confirm!} />
