<!-- Asks before something that cannot be taken back. Open it with show(). With `type` the person has to type that text first. -->
<script lang="ts" module>
  export type Ask = { title: string; text: string; yes: string; act: () => Promise<unknown>; /** What exactly is lost, one line each. */ lost?: string[]; type?: string; /** It can be brought back, so the dialog does not say that it is final. */ undo?: boolean };
</script>

<script lang="ts">
  import { message } from '../lib/api';
  import Icon from './Icon.svelte';
  let dialog: HTMLDialogElement;
  let field = $state<HTMLInputElement>();
  let cancelBtn = $state<HTMLButtonElement>();
  let ask = $state.raw<Ask>();
  let typed = $state('');
  let error = $state('');
  let busy = $state(false);
  let returnFocusTo: HTMLElement | null = null;
  const ready = $derived(!ask?.type || typed === ask.type);

  export function show(next: Ask) {
    returnFocusTo = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    ask = next;
    typed = error = '';
    dialog.showModal();
    requestAnimationFrame(() => (next.type ? field : cancelBtn)?.focus());
  }
  function close() {
    if (!busy && dialog.open) dialog.close();
  }
  function onClose() {
    const target = returnFocusTo;
    returnFocusTo = null;
    // What was deleted took its button with it.
    if (target?.isConnected) target.focus(); else document.getElementById('main')?.focus({ preventScroll: true });
  }
  function onBackdropClick(e: MouseEvent) {
    if (e.target === dialog) close();
  }
  async function go(e: SubmitEvent) {
    e.preventDefault(); if (!ready || busy) return;
    busy = true; error = '';
    try { await ask!.act(); dialog.close(); } catch (e) { error = message(e); }
    busy = false;
  }
</script>

<dialog bind:this={dialog} class="confirm" aria-labelledby="confirm-title" aria-describedby="confirm-text" oncancel={e => { if (busy) e.preventDefault(); }} onclose={onClose} onclick={onBackdropClick}>
  {#if ask}<form method="post" onsubmit={go}>
    <header class="line"><h2 id="confirm-title">{ask.title}</h2><button type="button" class="link" aria-label="Close" disabled={busy} onclick={close}><Icon name="close" /></button></header>
    {#if ask.type && !ask.undo}<div class="notice bad"><Icon name="warn" /><p><strong>This cannot be undone.</strong></p></div>{/if}
    <p id="confirm-text">{ask.text}</p>
    {#if ask.lost?.length}<ul class="lost">{#each ask.lost as l (l)}<li>{l}</li>{/each}</ul>{/if}
    {#if ask.type}<div class="field"><label for="confirm-type">To confirm, type <code>{ask.type}</code></label><input id="confirm-type" bind:this={field} bind:value={typed} autocomplete="off" autocapitalize="off" spellcheck="false" /></div>{/if}
    <p class="bad" role="alert" hidden={!error}>{error}</p>
    <div class="actions"><button type="button" class="button" bind:this={cancelBtn} disabled={busy} onclick={close}>Cancel</button><button class={['button', ask.type ? 'destroy' : 'danger']} disabled={busy || !ready}>{busy ? 'Working' : ask.yes}</button></div>
  </form>{/if}
</dialog>
