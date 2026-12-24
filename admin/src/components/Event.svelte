<script lang="ts">
  import { onMount } from 'svelte';
  import { sayEvent } from '../lib/words';
  import Blank from './Blank.svelte';
  import Shell from './Shell.svelte';
  import EventPage from './EventPage.svelte';

  let name = $state('');
  let by = $state('');

  /** Stays in the address, so it can be shared. */
  function split(key: string) {
    by = key;
    const q = new URLSearchParams(location.search);
    if (key) q.set('by', key);
    else q.delete('by');
    history.replaceState(null, '', `${location.pathname}?${q}`);
  }

  onMount(() => {
    const q = new URLSearchParams(location.search);
    name = q.get('name') ?? '';
    by = q.get('by') ?? '';
  });
</script>

<Shell page="reports" title={app => name ? sayEvent(name, app) : 'What people do'} filters crumbs={[{ name: 'Reports', href: '/reports/' }]}>
  {#snippet children(context)}
    {#if context.app && name}
      <EventPage {...context} app={context.app} {name} {by} {split} />
    {:else}
      <Blank icon="reports" title="Nothing here" text="This address does not lead to anything people do.">
        <a class="button main" href={context.to('/reports/')}>All reports</a>
      </Blank>
    {/if}
  {/snippet}
</Shell>
