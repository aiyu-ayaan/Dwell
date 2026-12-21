<script lang="ts">
  import Shell from './Shell.svelte';
  import LoginsPage from './LoginsPage.svelte';
</script>

<Shell page="logins" title="Login services" lead="Let your team sign in with an account they already have.">
  {#snippet children(context)}<LoginsPage {...context} />{/snippet}
</Shell>
