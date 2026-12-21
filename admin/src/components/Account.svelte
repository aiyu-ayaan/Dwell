<script lang="ts">
  import Shell from './Shell.svelte';
  import AccountPage from './AccountPage.svelte';
</script>

<Shell page="account" title="Your account" lead="">
  {#snippet children(context)}<AccountPage {...context} />{/snippet}
</Shell>
