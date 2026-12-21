<script lang="ts">
  import { api, message } from '../lib/api';
  import Password from './Password.svelte';
  let email = $state(''), name = $state(''), password = $state(''), error = $state(''), busy = $state(false);

  async function submit(e: SubmitEvent) {
    e.preventDefault(); busy = true; error = '';
    try { await api('POST', '/sign-up', { email, name, password }); location.replace('/'); } catch (e) { error = message(e); busy = false; }
  }
</script>

<div class="form">
  <header><h1>Set up Dwell</h1><p class="soft">You are the first person here, so you become the owner. You can add your team afterwards.</p></header>
  <form method="post" onsubmit={submit}>
    <div class="field"><label for="name">Your name</label><input id="name" name="name" bind:value={name} required maxlength="100" autocomplete="name" aria-invalid={!!error || undefined} aria-describedby={error ? 'sign-up-error' : undefined} /></div>
    <div class="field"><label for="email">Email address</label><input id="email" name="email" type="email" bind:value={email} required autocomplete="username" aria-invalid={!!error || undefined} aria-describedby={error ? 'sign-up-error' : undefined} /></div>
    <Password bind:value={password} fresh invalid={!!error} errorId={error ? 'sign-up-error' : ''} />
    <p id="sign-up-error" class="bad" role="alert" hidden={!error}>{error}</p>
    <button class="button main" disabled={busy}>{busy ? 'Creating your account' : 'Create your account'}</button>
  </form>
</div>
