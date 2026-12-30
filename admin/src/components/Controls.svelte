<script lang="ts">
  import Shell from './Shell.svelte';
  import ControlsPage from './ControlsPage.svelte';
</script>

<Shell page="controls" title="Controls" lead="Change your apps without an update. Developers call this remote config. Never write passwords here, anyone with the app could read them.">
  {#snippet children({ apps, every, app, dev })}{#key dev}<ControlsPage {apps} {every} {app} {dev} />{/key}{/snippet}
</Shell>
