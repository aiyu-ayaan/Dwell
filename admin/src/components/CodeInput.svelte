<!-- A code from the authenticator app. Somebody without the phone changes over to a recovery code. -->
<script lang="ts">
  import { tick } from 'svelte';
  let { value = $bindable(''), id = 'code', errorId = '', recovery = true, focus = false }: { value?: string; id?: string; errorId?: string; /** A recovery code is possible too. */ recovery?: boolean; focus?: boolean } = $props();
  let written = $state(false), input: HTMLInputElement;
  $effect(() => { if (focus) input.focus(); });
  async function change() { written = !written; value = ''; await tick(); input.focus(); }
</script>

<div class="field">
  <label for={id}>{written ? 'Recovery code' : 'Code from the app'}</label>
  <input {id} name="code" bind:this={input!} bind:value required inputmode={written ? 'text' : 'numeric'} autocomplete={written ? 'off' : 'one-time-code'} autocapitalize="off" spellcheck="false" maxlength="40" aria-invalid={!!errorId || undefined} aria-describedby={`${id}-help${errorId ? ` ${errorId}` : ''}`} />
  <small id="{id}-help">{written ? 'One of the ten codes you saved. Each one works once.' : 'Six digits. The app shows new ones every 30 seconds.'}</small>
  {#if recovery}<div><button type="button" class="link flush" onclick={change}>{written ? 'Use the app instead' : 'No phone? Use a recovery code'}</button></div>{/if}
</div>
