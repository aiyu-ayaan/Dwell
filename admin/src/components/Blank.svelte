<!-- Nothing to show: what that means, and what to do next. -->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import Icon, { type IconName } from './Icon.svelte';
  let { icon, title, text, children }: { icon: IconName; title: string; text: string; children?: Snippet } = $props();
</script>

<section class="blank"><span class="sign"><Icon name={icon} /></span><h2>{title}</h2><p class="soft">{text}</p>{@render children?.()}</section>
