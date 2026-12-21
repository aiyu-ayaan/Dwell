<script lang="ts">
  import type { Overview, Usage } from '../lib/api';
  import Shell from './Shell.svelte';
  import Load from './Load.svelte';
  import ReportsPage from './ReportsPage.svelte';
</script>

<Shell page="reports" title="Reports" filters>
  {#snippet children(context)}<Load path="/reports/usage?{context.query}">{#snippet children(data: Usage | null)}<Load path="/reports?{context.query}">{#snippet children(all: Overview | null)}<ReportsPage {data} {all} {...context} />{/snippet}</Load>{/snippet}</Load>{/snippet}
</Shell>
