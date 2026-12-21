<script lang="ts">
  import { api, message } from '../lib/api';
  import Password from './Password.svelte';
  let password = $state(''), error = $state(''), busy = $state(false);

  async function submit(e: SubmitEvent) {
    e.preventDefault(); busy = true; error = '';
    try { await api('PUT', '/me/password', { new: password }); location.replace('/'); } catch (e) { error = message(e); busy = false; }
  }
</script>

<div class="form">
  <header><h1>Choose your own password</h1><p class="soft">An owner made the password you just used. From now on only you should know it.</p></header>
  <form method="post" onsubmit={submit}>
    <Password bind:value={password} fresh invalid={!!error} errorId={error ? 'new-password-error' : ''} />
    <p id="new-password-error" class="bad" role="alert" hidden={!error}>{error}</p>
    <button class="button main" disabled={busy}>{busy ? 'Saving' : 'Save and continue'}</button>
  </form>
</div>
