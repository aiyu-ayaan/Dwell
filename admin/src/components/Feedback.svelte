<script lang="ts">
  import Shell from './Shell.svelte';
  import FeedbackList from './FeedbackList.svelte';
</script>

<Shell page="feedback" title="Feedback" lead="What people write to you from inside your apps, and how they rate them.">
  {#snippet children({ apps, app, dev, reload })}{#key dev}<FeedbackList {apps} {app} {dev} {reload} />{/key}{/snippet}
</Shell>
