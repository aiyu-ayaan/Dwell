<!-- undefined or null: what was typed is not a value yet. -->
<script lang="ts">
  import type { Kind } from '../lib/api';
  let { kind, value = $bindable(), label, disabled = false }: { kind: Kind; value: unknown; label: string; disabled?: boolean } = $props();
  // svelte-ignore state_referenced_locally -- only the start, afterwards the person types
  let text = $state(kind === 'json' ? JSON.stringify(value, null, 2) : '');
  function parse() { try { value = JSON.parse(text); } catch { value = undefined; } }
</script>

{#if kind === 'switch'}<select aria-label={label} {disabled} bind:value={() => String(value), v => (value = v === 'true')}><option value="true">On</option><option value="false">Off</option></select>
{:else if kind === 'number'}<input type="number" step="any" aria-label={label} {disabled} bind:value />
{:else if kind === 'text'}<input type="text" aria-label={label} {disabled} bind:value />
{:else}<textarea aria-label={label} rows="4" spellcheck="false" {disabled} bind:value={text} oninput={parse}></textarea>{#if value === undefined}<small class="bad" role="alert">This code has a mistake.</small>{/if}{/if}
