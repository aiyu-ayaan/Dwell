<script lang="ts">
  import Shell from './Shell.svelte';
  import TeamPage from './TeamPage.svelte';
</script>

<Shell page="team" title="Team" lead="Who can see and change what. Dwell sends no email, so you pass links and passwords on yourself.">
  {#snippet children(context)}<TeamPage {...context} />{/snippet}
</Shell>
