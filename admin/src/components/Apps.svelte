<script lang="ts">
  import Shell from './Shell.svelte';
  import AppsPage from './AppsPage.svelte';
</script>

<Shell page="apps" title="Apps" lead="Every app has its own numbers, controls and keys.">
  {#snippet children(context)}<AppsPage {...context} />{/snippet}
</Shell>
