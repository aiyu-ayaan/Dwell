<script lang="ts">
  import { onMount } from 'svelte';
  import type { Person } from '../lib/api';
  import Shell from './Shell.svelte';
  import Load from './Load.svelte';
  import PersonPage from './PersonPage.svelte';
  let id = $state(''), of = $state(0);
  onMount(() => { const q = new URLSearchParams(location.search); id = q.get('id') ?? ''; of = Number(q.get('of')); });
</script>

<Shell page="people" title="Unknown visitor" filters crumbs={[{ name: 'People', href: '/people/' }]}>
  {#snippet children(context)}{@const app = context.apps.find(a => a.id === of)}
    {#if app && /^[0-9a-f-]{36}$/.test(id)}
      <!-- Not again and again: each time is a line in the change log. -->
      <Load path="/apps/{of}/people/{id}?days={context.days}" every={0}>{#snippet children(data: Person)}<PersonPage {...context} {data} {id} from={app} />{/snippet}</Load>
    {:else}<p>This address does not lead to a person. <a href="/people/">All people</a></p>{/if}{/snippet}
</Shell>
