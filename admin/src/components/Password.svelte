<script lang="ts">
  let { value = $bindable(''), fresh = false }: { value?: string; fresh?: boolean } = $props();
  let shown = $state(false);
</script>

<div class="field">
  <label for="password">{fresh ? 'Choose a password' : 'Password'}</label>
  <div class="reveal">
    <input id="password" name="password" type={shown ? 'text' : 'password'} bind:value required minlength={fresh ? 12 : undefined} autocomplete={fresh ? 'new-password' : 'current-password'} aria-describedby={fresh ? 'password-help' : undefined} />
    <button type="button" aria-label={shown ? 'Hide password' : 'Show password'} onclick={() => (shown = !shown)}>{shown ? 'Hide' : 'Show'}</button>
  </div>
  {#if fresh}<small id="password-help">At least 12 characters. A few random words are easy to remember.</small>{/if}
</div>
