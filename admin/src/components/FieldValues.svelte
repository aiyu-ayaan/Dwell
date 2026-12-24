<!-- One custom field: which values were sent, by how many people. -->
<script lang="ts">
  import type { Field, FieldNumbers } from '../lib/api';
  import { csv, download } from '../lib/csv';
  import { decimal, keyFor, nameField, number, sayField } from '../lib/words';
  import Bars from './Bars.svelte';
  import Counted from './Counted.svelte';
  import Load from './Load.svelte';
  let { field, event, query, edit }: { field: Field; /** Only what was sent with it. */ event?: string; query: string; /** Missing for people who may only look. */ edit?: () => void } = $props();
  const FEW = 5;
  let all = $state(false);
  const sheet = (n: FieldNumbers) => download(`dwell-${keyFor(event ?? '') || 'field'}-${keyFor(field.key) || 'values'}.csv`, csv([[nameField(field), 'People', 'Times'], ...n.values.map(v => [sayField(v.value), v.people, v.times])]));
</script>

<section class="card"><header class="line"><div><h3>{nameField(field)}</h3>{#if field.about}<p class="soft small">{field.about}</p>{/if}<code class="dev">{field.key}</code></div>
    {#if edit}<button type="button" class="link" onclick={edit}>{field.described ? 'Edit' : 'Rename'}<span class="sr"> {nameField(field)}</span></button>{/if}</header>
  <Load path="/reports/field?{query}&{new URLSearchParams({ key: field.key, ...(event && { event }) })}" small>{#snippet children(n: FieldNumbers)}
    {#if n.times}
      {#if n.numbers}<dl class="defs tight">{#each [['Typical', n.numbers.typical, 'half are lower'], ['Average', n.numbers.average, ''], ['Lowest', n.numbers.low, ''], ['Highest', n.numbers.high, ''], ['Together', n.numbers.total, 'all added up']] as const as [title, value, text] (title)}<div><dt>{title}</dt><dd>{decimal(value)}{field.unit ? ` ${field.unit}` : ''}{#if text}<small>{text}</small>{/if}</dd></div>{/each}</dl>{/if}
      <Bars total={n.people} rows={n.values.slice(0, all ? undefined : FEW).map(v => ({ name: sayField(v.value, field.unit), note: `${number(v.times)} ${v.times === 1 ? 'time' : 'times'}`, people: v.people }))} />
      <div class="actions">{#if n.values.length > FEW}<button type="button" class="link" aria-expanded={all} onclick={() => (all = !all)}>{all ? `Show only ${FEW}` : `Show ${n.different > n.values.length ? `the first ${n.values.length} of ${number(n.different)}` : `all ${n.values.length}`}`}</button>{/if}<button type="button" class="link" onclick={() => sheet(n)}>Download<span class="sr"> {nameField(field)} as a spreadsheet</span></button></div>
    {:else}<p class="soft">Nobody sent this in these days.</p>{/if}{/snippet}</Load><Counted of={['field']} /></section>
