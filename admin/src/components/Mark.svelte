<!-- The picture of an app, or its first letter. -->
<script lang="ts">
  import type { App } from '../lib/api';
  let { app, tiny = false }: { app: Pick<App, 'name' | 'icon' | 'tone'>; tiny?: boolean } = $props();
  let broken = $state<string>(); // the address that did not load
</script>

<span class={['mark', tiny && 'tiny', app.icon && app.icon !== broken && 'picture']} style:--c="var(--app{app.tone || 1})" aria-hidden="true">
  {#if app.icon && app.icon !== broken}<img src={app.icon} alt="" referrerpolicy="no-referrer" onerror={() => (broken = app.icon!)} />{:else}{[...app.name][0]?.toUpperCase()}{/if}
</span>
