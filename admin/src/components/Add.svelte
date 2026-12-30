<script lang="ts">
  import { onMount } from 'svelte';
  import type { App } from '../lib/api';
  import Shell, { type Context } from './Shell.svelte';
  import AddPage from './AddPage.svelte';
  import ConnectPage from './ConnectPage.svelte';
  let id = $state(0), ready = $state(false);
  onMount(() => { id = Number(new URLSearchParams(location.search).get('connect')); ready = true; });
</script>

{#snippet content(context: Context, app: App | undefined)}
  {#if !ready}{''}{:else if app}<ConnectPage {app} reload={context.reload} />{:else if id}<p>This app is gone, or you may not see it. <a href="/settings/">All apps</a></p>{:else if context.owner}<AddPage {...context} />{:else}<p class="soft">Only owners can add an app.</p>{/if}
{/snippet}

<Shell page="add" title={id ? 'Connect an app' : 'Add app'} lead={id ? 'A developer has to do this once. You only pass on the instructions.' : 'One app can run on the web, on desktop and on Android. Add it once.'} crumbs={[{ name: 'Apps', href: '/settings/' }]}>
  {#snippet children(context)}{@render content(context, context.every.find(a => a.id === id))}{/snippet}
</Shell>
