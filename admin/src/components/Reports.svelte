<script lang="ts">
  import type { Field, Overview, Usage } from '../lib/api';
  import AppsReport from './AppsReport.svelte';
  import Shell from './Shell.svelte';
  import Load from './Load.svelte';
  import ReportsPage from './ReportsPage.svelte';
</script>

<Shell page="reports" title="Reports" filters>
  {#snippet children(context)}<Load path="/reports/usage?{context.query}">{#snippet children(data: Usage | null)}<Load path="/reports?{context.query}">{#snippet children(all: Overview | null)}{@const app = context.app}{#if app}<Load path="/apps/{app.id}/fields">{#snippet children(fields: Field[], load)}<ReportsPage {data} {all} {fields} again={load} {...context} {app} />{/snippet}</Load>{:else}<AppsReport {data} {all} {...context} />{/if}{/snippet}</Load>{/snippet}</Load>{/snippet}
</Shell>
