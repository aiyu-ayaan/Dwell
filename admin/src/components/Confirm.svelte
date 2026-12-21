<!-- Asks before something that cannot be taken back. Open it with show(). -->
<script lang="ts">
  import { message } from '../lib/api';
  let dialog: HTMLDialogElement, title = $state(''), text = $state(''), yes = $state(''), error = $state(''), busy = $state(false), act: () => Promise<unknown>;
  export function show(ask: { title: string; text: string; yes: string; act: () => Promise<unknown> }) { ({ title, text, yes, act } = ask); error = ''; dialog.showModal(); }
  async function go() { busy = true; error = ''; try { await act(); dialog.close(); } catch (e) { error = message(e); } busy = false; }
</script>

<dialog bind:this={dialog} aria-labelledby="confirm-title">
  <h2 id="confirm-title">{title}</h2>
  <p>{text}</p>
  <p class="bad" role="alert" hidden={!error}>{error}</p>
  <div class="actions"><button class="button" onclick={() => dialog.close()}>Cancel</button><button class="button danger" disabled={busy} onclick={go}>{yes}</button></div>
</dialog>
