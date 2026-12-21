<script lang="ts">
  import type { Places } from '../lib/api';
  import Shell from './Shell.svelte';
  import Load from './Load.svelte';
  import PlacesPage from './PlacesPage.svelte';
</script>

<Shell page="places" title="Places" filters>
  {#snippet children(context)}<Load path="/reports/places?{context.query}">{#snippet children(data: Places | null)}<PlacesPage {data} {...context} />{/snippet}</Load>{/snippet}
</Shell>
