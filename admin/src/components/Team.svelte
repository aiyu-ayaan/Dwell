<script lang="ts">
  import Settings from './Settings.svelte';
  import TeamPage from './TeamPage.svelte';
</script>

<Settings section="team" title="Team" lead="Who can see and change what. Dwell sends no email, so you pass links and passwords on yourself.">
  {#snippet children(context)}<TeamPage {...context} />{/snippet}
</Settings>
