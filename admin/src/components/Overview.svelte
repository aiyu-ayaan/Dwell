<script lang="ts">
  import Shell from './Shell.svelte';
  import Load from './Load.svelte';
  import OverviewPage from './OverviewPage.svelte';
  import type { Overview } from '../lib/api';
</script>

<Shell page="overview" title="Overview" filters>
  {#snippet children(context)}<Load path="/reports?{context.query}">{#snippet children(data: Overview | null)}<OverviewPage {data} {...context} />{/snippet}</Load>{/snippet}
</Shell>
