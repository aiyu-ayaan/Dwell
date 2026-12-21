<!-- Something that is shown once: a link, a password, a key. -->
<script lang="ts">
  import { copy } from '../lib/toast.svelte';
  let { label, value }: { label: string; value: string } = $props();
</script>

<div class="secret"><span class="soft">{label}</span><code>{value}</code><button type="button" class="button" onclick={() => copy(value)}>Copy</button></div>
