<script lang="ts">
  import AppsReport from './AppsReport.svelte';
  import Shell from './Shell.svelte';
  import ReportsPage from './ReportsPage.svelte';
</script>

<Shell page="reports" title="Reports" filters>
  {#snippet children(context)}
    {#if context.app}
      <ReportsPage {...context} app={context.app} />
    {:else}
      <AppsReport {...context} />
    {/if}
  {/snippet}
</Shell>
