<script lang="ts">
  let { value = $bindable(''), fresh = false, invalid = false, errorId = '' }: { value?: string; fresh?: boolean; invalid?: boolean; errorId?: string } = $props();
  let shown = $state(false);
  const describedBy = $derived([fresh ? 'password-help' : '', errorId].filter(Boolean).join(' ') || undefined);
</script>

<div class="field">
  <label for="password">{fresh ? 'Choose a password' : 'Password'}</label>
  <div class="reveal">
    <input id="password" name="password" type={shown ? 'text' : 'password'} bind:value required minlength={fresh ? 12 : undefined} autocomplete={fresh ? 'new-password' : 'current-password'} aria-invalid={invalid || undefined} aria-describedby={describedBy} />
    <button type="button" aria-pressed={shown} aria-label={shown ? 'Hide password' : 'Show password'} onclick={() => (shown = !shown)}>{shown ? 'Hide' : 'Show'}</button>
  </div>
  {#if fresh}<small id="password-help">At least 12 characters. A few random words are easy to remember.</small>{/if}
</div>
