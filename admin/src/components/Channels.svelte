<script lang="ts">
  import Settings from './Settings.svelte';
  import ChannelsPage from './ChannelsPage.svelte';
</script>

<Settings section="notifications" title="Notifications" lead="Hear about new feedback and ratings where your team already is.">
  {#snippet children(context)}<ChannelsPage {...context} />{/snippet}
</Settings>
