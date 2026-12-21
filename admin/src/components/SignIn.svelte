<script lang="ts">
  import { onMount } from 'svelte';
  import { api, message, returnError } from '../lib/api';
  import Password from './Password.svelte';
  import Services from './Services.svelte';
  let email = $state(''), password = $state(''), error = $state(''), busy = $state(false);

  onMount(() => { error = returnError(location.search); });
  async function submit(e: SubmitEvent) {
    e.preventDefault(); busy = true; error = '';
    try { await api('POST', '/sign-in', { email, password }); location.replace('/'); } catch (e) { error = message(e); busy = false; }
  }
</script>

<div class="form">
  <header><h1>Sign in</h1><p class="soft">New here? Open your invite link, or use the password an owner gave you.</p></header>
  <!-- "post": if the script has not loaded yet, the password must not end up in the address. -->
  <form method="post" onsubmit={submit}>
    <div class="field"><label for="email">Email address</label><input id="email" name="email" type="email" bind:value={email} required autocomplete="username" aria-invalid={!!error || undefined} aria-describedby={error ? 'sign-in-error' : undefined} /></div>
    <Password bind:value={password} invalid={!!error} errorId={error ? 'sign-in-error' : ''} />
    <p id="sign-in-error" class="bad" role="alert" hidden={!error}>{error}</p>
    <button class="button main" disabled={busy}>{busy ? 'Signing in' : 'Sign in'}</button>
  </form>
  <Services bind:error />
</div>
