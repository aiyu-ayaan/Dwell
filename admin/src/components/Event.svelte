<script lang="ts">
  import { onMount } from 'svelte';
  import type { EventNumbers, Field } from '../lib/api';
  import { sayEvent } from '../lib/words';
  import Shell from './Shell.svelte';
  import EventPage from './EventPage.svelte';
  import Load from './Load.svelte';
  let name = $state(''), by = $state('');
  /** Stays in the address, so it can be shared. */
  function split(key: string) { by = key; const q = new URLSearchParams(location.search); if (key) q.set('by', key); else q.delete('by'); history.replaceState(null, '', `${location.pathname}?${q}`); }
  onMount(() => { const q = new URLSearchParams(location.search); name = q.get('name') ?? ''; by = q.get('by') ?? ''; });
</script>

<Shell page="reports" title={name ? sayEvent(name) : 'What people do'} filters crumbs={[{ name: 'Reports', href: '/reports/' }]}>
  {#snippet children(context)}{@const app = context.app}
    {#if app && name}
      <Load path="/reports/event?{context.query}&{new URLSearchParams({ name, ...(by && { by }) })}">{#snippet children(data: EventNumbers)}<Load path="/apps/{app.id}/fields">{#snippet children(fields: Field[], load)}<EventPage {...context} {data} {fields} {app} {name} {by} split={split} again={load} />{/snippet}</Load>{/snippet}</Load>
    {:else}<p>This address does not lead to anything people do. <a href={context.to('/reports/')}>All reports</a></p>{/if}{/snippet}
</Shell>
