<script lang="ts">
  import Settings from './Settings.svelte';
  import AccountPage from './AccountPage.svelte';
</script>

<Settings section="account" title="Your account" lead="Only you see this.">
  {#snippet children(context)}<AccountPage {...context} />{/snippet}
</Settings>
