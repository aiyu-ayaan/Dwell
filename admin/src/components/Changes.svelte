<script lang="ts">
  import Shell from './Shell.svelte';
  import ChangesPage from './ChangesPage.svelte';
</script>

<Shell page="changes" title="Changes" lead="Who changed what. The newest 200.">
  {#snippet children(context)}<ChangesPage {...context} />{/snippet}
</Shell>
