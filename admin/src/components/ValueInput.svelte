<!-- undefined or null: what was typed is not a value yet. -->
<script lang="ts">
  import type { Kind } from '../lib/api';
  let { kind, value = $bindable(), label, disabled = false }: { kind: Kind; value: unknown; label: string; disabled?: boolean } = $props();
  const uid = $props.id();
  // svelte-ignore state_referenced_locally -- only the start, afterwards the person types
  let text = $state(kind === 'json' ? JSON.stringify(value, null, 2) : '');
  const jsonBad = $derived(kind === 'json' && value === undefined);
  const numberBad = $derived(kind === 'number' && (value === undefined || value === null || Number.isNaN(value)));
  const errId = $derived(`${uid}-err`);
  function parse() { try { value = JSON.parse(text); } catch { value = undefined; } }
</script>

{#if kind === 'switch'}
  <select aria-label={label} {disabled} bind:value={() => String(value), v => (value = v === 'true')}><option value="true">On</option><option value="false">Off</option></select>
{:else if kind === 'number'}
  <input type="number" step="any" aria-label={label} aria-invalid={numberBad ? 'true' : undefined} aria-describedby={numberBad ? errId : undefined} {disabled} bind:value />
  {#if numberBad}<small id={errId} class="bad" role="alert">Enter a number.</small>{/if}
{:else if kind === 'text'}
  <input type="text" aria-label={label} {disabled} bind:value />
{:else}
  <textarea aria-label={label} aria-invalid={jsonBad ? 'true' : undefined} aria-describedby={jsonBad ? errId : undefined} rows="4" spellcheck="false" {disabled} bind:value={text} oninput={parse}></textarea>
  {#if jsonBad}<small id={errId} class="bad" role="alert">This code has a mistake.</small>{/if}
{/if}
