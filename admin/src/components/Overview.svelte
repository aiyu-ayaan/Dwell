<script lang="ts">
  import Shell from './Shell.svelte';
  import OverviewPage from './OverviewPage.svelte';
</script>

<Shell page="overview" title="Overview" filters>
  {#snippet children(context)}<OverviewPage {...context} />{/snippet}
</Shell>
