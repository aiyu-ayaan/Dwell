<script lang="ts">
  import type { Usage } from '../lib/api';
  import Shell from './Shell.svelte';
  import Load from './Load.svelte';
  import ReportsPage from './ReportsPage.svelte';
</script>

<Shell page="reports" title="Reports" filters>
  {#snippet children(context)}<Load path="/reports/usage?{context.query}">{#snippet children(data: Usage | null)}<ReportsPage {data} {...context} />{/snippet}</Load>{/snippet}
</Shell>
