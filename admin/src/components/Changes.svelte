<script lang="ts">
  import Settings from './Settings.svelte';
  import ChangesPage from './ChangesPage.svelte';
</script>

<Settings section="changes" title="Change log" lead="Who changed what, and who looked at a person. The newest 200.">
  {#snippet children(context)}<ChangesPage {...context} />{/snippet}
</Settings>
