<script lang="ts">
  import Settings from './Settings.svelte';
  import AgentsPage from './AgentsPage.svelte';
</script>

<Settings section="agents" title="AI agents" lead="Let an AI agent such as Claude, GitHub Copilot or Antigravity read your reports, change controls and learn how to add Dwell to your apps.">
  {#snippet children(context)}<AgentsPage {...context} />{/snippet}
</Settings>
