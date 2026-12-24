<script lang="ts">
  import { onMount } from 'svelte';
  import { api, message, type Provider } from '../lib/api';
  import { ROLE } from '../lib/words';
  import { setTheme, theme, type ThemeChoice } from '../lib/theme.svelte';
  import { note } from '../lib/toast.svelte';
  import type { Context } from './Shell.svelte';
  import Password from './Password.svelte';
  import SecondFactor from './SecondFactor.svelte';
  let { me, reload }: Context = $props();
  let old = $state(''), fresh = $state(''), problem = $state(''), error = $state(''), busy = $state(false), services = $state<Provider[]>([]);

  onMount(async () => { try { services = await api('GET', '/sign-in'); } catch (e) { error = message(e); } });
  async function change(e: SubmitEvent) {
    e.preventDefault(); busy = true; problem = '';
    try { await api('PUT', '/me/password', { old: old || undefined, new: fresh }); old = fresh = ''; note('Password changed. You are signed out everywhere else'); await reload(); } catch (e) { problem = message(e); }
    busy = false;
  }
  async function connect(p: Provider) { try { location.href = (await api<{ url: string }>('POST', `/me/providers/${p.id}`)).url; } catch (e) { error = message(e); } }
  async function disconnect(p: Provider) { try { await api('DELETE', `/me/providers/${p.id}`); note(`${p.name} disconnected`); await reload(); } catch (e) { error = message(e); } }
</script>

<section class="card"><header><h2>{me.member.name}</h2><p class="soft">{me.member.email}</p></header><p>{me.member.role ? `${ROLE[me.member.role]}, all apps.` : 'You have access to single apps.'}</p></section>
<section class="card">
  <header><h2>Theme</h2><p class="soft">Choose how Dwell looks on this device.</p></header>
  <div class="choices" role="radiogroup" aria-label="Theme">
    {#each [['system', 'Auto', 'Follow your device'], ['light', 'Light', 'Always bright'], ['dark', 'Dark', 'Always dark']] as [value, label, detail] (value)}
      <label class="choice">
        <input type="radio" name="theme" {value} checked={theme.choice === value} onchange={() => setTheme(value as ThemeChoice)} />
        <span><strong>{label}</strong><small>{detail}</small></span>
      </label>
    {/each}
  </div>
</section>
<section class="card"><header><h2>{me.has_password ? 'Change your password' : 'Set a password'}</h2><p class="soft">You are then signed out on every other device.</p></header>
  <form method="post" onsubmit={change}>
    <input class="sr" type="text" value={me.member.email} autocomplete="username" readonly tabindex="-1" aria-hidden="true" />
    {#if me.has_password}<div class="field"><label for="old">Old password</label><input id="old" type="password" bind:value={old} required autocomplete="current-password" aria-invalid={!!problem || undefined} aria-describedby={problem ? 'account-pw-error' : undefined} /></div>{/if}
    <Password bind:value={fresh} fresh invalid={!!problem} errorId={problem ? 'account-pw-error' : ''} />
    <p id="account-pw-error" class="bad" role="alert" hidden={!problem}>{problem}</p>
    <div><button class="button main" disabled={busy}>Save password</button></div>
  </form></section>
{#if me.has_password}<SecondFactor {me} {reload} />{/if}
{#if error}<p class="bad" role="alert">{error}</p>{/if}
{#if services.length}<section class="card"><header><h2>Login services</h2><p class="soft">Connect one to sign in with it instead of your password.</p></header>
  <ul class="rows">{#each services as p (p.id)}<li class="line"><strong>{p.name}</strong>{#if me.providers.includes(p.id)}<button type="button" class="button" onclick={() => disconnect(p)}>Disconnect</button>{:else}<button type="button" class="button" onclick={() => connect(p)}>Connect</button>{/if}</li>{/each}</ul></section>{/if}
