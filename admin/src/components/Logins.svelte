<script lang="ts">
  import Settings from './Settings.svelte';
  import LoginsPage from './LoginsPage.svelte';
</script>

<Settings section="logins" title="Login services" lead="Let your team sign in with an account they already have.">
  {#snippet children(context)}<LoginsPage {...context} />{/snippet}
</Settings>
