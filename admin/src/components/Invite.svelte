<script lang="ts">
  import { onMount } from 'svelte';
  import { api, message } from '../lib/api';
  import CodeStep from './CodeStep.svelte';
  import Password from './Password.svelte';
  import Services from './Services.svelte';
  let token = $state<string>(), name = $state(''), password = $state(''), error = $state(''), busy = $state(false), step = $state(false);

  const read = () => (token = location.hash.slice(1));
  onMount(read);
  async function submit(e: SubmitEvent) {
    e.preventDefault(); busy = true; error = '';
    try { if (await api<object | undefined>('POST', '/invites/accept', { token, name, password })) step = true; else location.replace('/'); } catch (e) { error = message(e); busy = false; }
  }
</script>

<svelte:window onhashchange={read} />
<!-- The link is used up, so the way back is the sign-in page. -->
{#if step}<CodeStep again={() => location.replace('/sign-in/')} />{:else}
<div class="form">
  {#if token === ''}
    <header><h1>This link is not complete</h1><p class="soft">Copy the whole link from the message you got, or ask an owner for a new one.</p></header>
    <a class="button" href="/sign-in/">Go to sign in</a>
  {:else}
    <header><h1>Join your team</h1><p class="soft">Choose how you want to sign in from now on. This link works once.</p></header>
    <form method="post" onsubmit={submit}>
      <div class="field"><label for="name">Your name</label><input id="name" name="name" bind:value={name} maxlength="100" autocomplete="name" aria-invalid={!!error || undefined} aria-describedby={error ? 'name-help invite-error' : 'name-help'} /><small id="name-help">Your team sees it. Leave it empty to show your email address, or if you were here before.</small></div>
      <Password bind:value={password} fresh invalid={!!error} errorId={error ? 'invite-error' : ''} />
      <p id="invite-error" class="bad" role="alert" hidden={!error}>{error}</p>
      <button class="button main" disabled={busy || !token}>{busy ? 'Joining' : 'Join'}</button>
    </form>
    {#if token}<Services invite={token} bind:error />{/if}
  {/if}
</div>{/if}
