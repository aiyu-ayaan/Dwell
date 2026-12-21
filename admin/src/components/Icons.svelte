<script lang="ts">
  import type { Platform } from '../lib/api';
  import { PLATFORM } from '../lib/words';
  import Icon from './Icon.svelte';
  let { on }: { on: Platform[] } = $props();
</script>

<span class="devices">{#each on as p (p)}<span title={PLATFORM[p]}><Icon name={p} /><span class="sr">{PLATFORM[p]} </span></span>{/each}</span>
