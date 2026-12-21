<!-- Something that is shown once: a link, a password, a key. -->
<script lang="ts">
  import { onDestroy } from 'svelte';
  import { copy } from '../lib/toast.svelte';
  let { label, value }: { label: string; value: string } = $props();
  let copied = $state(false);
  let timer: ReturnType<typeof setTimeout> | undefined;

  function onCopy() {
    copy(value);
    copied = true;
    clearTimeout(timer);
    timer = setTimeout(() => { copied = false; }, 2500);
  }
  onDestroy(() => clearTimeout(timer));
</script>

<div class="secret">
  <span class="soft">{label}</span>
  <code>{value}</code>
  <button type="button" class="button" onclick={onCopy}>{copied ? 'Copied' : 'Copy'}</button>
  <span class="sr" aria-live="polite">{copied ? `${label} copied` : ''}</span>
</div>
