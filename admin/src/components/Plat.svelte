<!-- Web, desktop or Android: always with its icon and its name. -->
<script lang="ts">
  import type { Platform } from '../lib/api';
  import { PLATFORM } from '../lib/words';
  import Icon from './Icon.svelte';
  let { on, text = '' }: { on: Platform; text?: string } = $props();
</script>

<span class="plat"><Icon name={on} />{text || PLATFORM[on]}</span>
