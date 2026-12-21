<!-- The rarer conditions of one line. They stay folded until one is used. -->
<script lang="ts">
  import type { Rule, System } from '../lib/api';
  import { HOW, SYSTEM } from '../lib/words';
  import Icon from './Icon.svelte';
  let { rule = $bindable() }: { rule: Rule } = $props();
  // svelte-ignore state_referenced_locally -- only at the start, afterwards the person opens and closes it
  const open = !!(rule.languages.length || rule.systems.length || rule.starts || rule.ends || rule.details.length);
  const list = (text: string) => text.split(',').map(t => t.trim()).filter(Boolean);
  function system(s: System, on: boolean) {
    rule.systems = (Object.keys(SYSTEM) as System[]).filter(q => q === s ? on : rule.systems.includes(q));
    if (rule.systems.length !== 1) rule.system_from = rule.system_below = null;
  }
  // The field shows the time of this computer, the server gets UTC.
  const local = (at: string | null) => { if (!at) return ''; const d = new Date(at); return new Date(+d - d.getTimezoneOffset() * 60_000).toISOString().slice(0, 16); };
  const utc = (text: string) => text ? new Date(text).toISOString() : null;
</script>

<details class="more line-more" {open}><summary>Language, system, time or something the app knows</summary><div class="in"><div class="fields">
  <label class="field"><span class="label">Languages</span><input type="text" placeholder="All" value={rule.languages.join(', ')} onchange={e => (rule.languages = list(e.currentTarget.value))} /><small>For example de, pt-BR. With pt you reach every kind of Portuguese.</small></label>
  <div class="field"><span class="label">Systems</span><div class="checks">{#each Object.entries(SYSTEM) as [s, name] (s)}<label><input type="checkbox" checked={rule.systems.includes(s as System)} onchange={e => system(s as System, e.currentTarget.checked)} />{name}</label>{/each}</div></div>
  {#if rule.systems.length === 1}<div class="pair"><label class="field"><span class="label">{SYSTEM[rule.systems[0]]} from</span><input type="text" placeholder="Any" value={rule.system_from ?? ''} onchange={e => (rule.system_from = e.currentTarget.value.trim() || null)} /></label><label class="field"><span class="label">{SYSTEM[rule.systems[0]]} before</span><input type="text" placeholder="Any" value={rule.system_below ?? ''} onchange={e => (rule.system_below = e.currentTarget.value.trim() || null)} /></label></div>{/if}
  <label class="field"><span class="label">Starts</span><input type="datetime-local" value={local(rule.starts)} onchange={e => (rule.starts = utc(e.currentTarget.value))} /><small>In the time of your computer. Empty means now.</small></label>
  <label class="field"><span class="label">Ends</span><input type="datetime-local" value={local(rule.ends)} onchange={e => (rule.ends = utc(e.currentTarget.value))} /><small>Afterwards the line no longer counts.</small></label>
</div>
  {#each rule.details as d, i (i)}
    <fieldset class="known"><legend class="sr">Something the app knows, {i + 1}</legend>
      <label class="field"><span class="label">What the app sends</span><input type="text" maxlength="100" placeholder="For example: plan" aria-invalid={!d.name.trim() || undefined} value={d.name} oninput={e => (d.name = e.currentTarget.value.trim())} /></label>
      <label class="field"><span class="label">Has to</span><select bind:value={d.how}>{#each Object.entries(HOW) as [h, text] (h)}<option value={h}>{text}</option>{/each}</select></label>
      <label class="field"><span class="label">{d.how === 'is' || d.how === 'contains' ? 'These values' : 'This number or version'}</span><input type="text" placeholder={d.how === 'is' || d.how === 'contains' ? 'For example: pro, team' : 'For example: 5'} aria-invalid={!d.values.length || undefined} value={d.values.join(', ')} onchange={e => (d.values = list(e.currentTarget.value))} /></label>
      <button type="button" class="button icon-only" aria-label="Remove what the app knows, {i + 1}" onclick={() => rule.details.splice(i, 1)}><Icon name="close" /></button>
    </fieldset>
  {/each}
  <div><button type="button" class="button" onclick={() => rule.details.push({ name: '', how: 'is', values: [] })}><Icon name="plus" />Something the app knows</button></div>
</div></details>

<style>
  .line-more { margin-top: .75rem; }
  .in { display: grid; gap: .75rem; }
  .known { display: grid; gap: .75rem; align-items: end; grid-template-columns: repeat(3, minmax(0, 1fr)) auto; }
  @media (max-width: 48rem) { .known { grid-template-columns: minmax(0, 1fr); justify-items: stretch; } .known .button { justify-self: start; } }
</style>
