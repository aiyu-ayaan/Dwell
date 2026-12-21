<script lang="ts">
  import type { App } from '../lib/api';
  import Mark from './Mark.svelte';
  let { app }: { app: App | undefined } = $props();
</script>

{#if app}<span class="tag"><Mark {app} tiny />{app.name}</span>{:else}<span class="soft">A deleted app</span>{/if}
