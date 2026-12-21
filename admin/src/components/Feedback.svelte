<script lang="ts">
  import Shell from './Shell.svelte';
  import FeedbackList from './FeedbackList.svelte';
</script>

<Shell page="feedback" title="Feedback" lead="What people write to you from inside your apps.">
  {#snippet children({ apps, app, reload })}<FeedbackList {apps} {app} {reload} />{/snippet}
</Shell>
