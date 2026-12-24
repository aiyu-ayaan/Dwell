<!-- The second step of signing in, after the password. -->
<script lang="ts">
  import { api, Failed, message } from '../lib/api';
  import CodeInput from './CodeInput.svelte';
  let { again }: { /** Back to the password, with a reason when it was not the person's wish. */ again: (reason: string) => void } = $props();
  let code = $state(''), error = $state(''), busy = $state(false);

  async function submit(e: SubmitEvent) {
    e.preventDefault(); busy = true; error = '';
    try { await api('POST', '/sign-in/code', { code }); location.replace('/'); } catch (e) {
      if (e instanceof Failed && e.status === 401) return again('That took too long. Sign in again.');
      error = message(e); busy = false;
    }
  }
</script>

<div class="form">
  <header><h1>Enter your code</h1><p class="soft">Open the authenticator app on your phone. If you have lost it and your recovery codes, ask an owner of your team to reset your two-step sign-in.</p></header>
  <form method="post" onsubmit={submit}>
    <CodeInput bind:value={code} errorId={error ? 'code-error' : ''} focus />
    <p id="code-error" class="bad" role="alert" hidden={!error}>{error}</p>
    <button class="button main" disabled={busy}>{busy ? 'Signing in' : 'Sign in'}</button>
    <button type="button" class="button" disabled={busy} onclick={() => again('')}>Back</button>
  </form>
</div>
