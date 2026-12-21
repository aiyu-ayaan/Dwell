<script lang="ts">
  import { onMount } from 'svelte';
  import Settings from './Settings.svelte';
  import AppPage from './AppPage.svelte';
  let id = $state(0);
  onMount(() => { id = Number(new URLSearchParams(location.search).get('id')); });
</script>

<Settings section="apps" title="App settings" lead="They count for this app only." crumbs={[{ name: 'Apps', href: '/settings/' }]}>
  {#snippet children(context)}{@const app = context.apps.find(a => a.id === id)}
    {#if app}<AppPage {...context} edited={app} />{:else}<p>This app is gone, or you may not see it. <a href="/settings/">All apps</a></p>{/if}{/snippet}
</Settings>
