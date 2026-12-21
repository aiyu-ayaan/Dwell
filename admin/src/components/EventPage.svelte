<!-- One thing people do: how it develops, and every detail that is sent with it. -->
<script lang="ts">
  import type { App, EventNumbers, EventPart, Field, Platform } from '../lib/api';
  import { change, nameField, number, outOf, PLATFORM } from '../lib/words';
  import type { Context } from './Shell.svelte';
  import Bars from './Bars.svelte';
  import Chart, { type Line } from './Chart.svelte';
  import Delta from './Delta.svelte';
  import FieldEditor from './FieldEditor.svelte';
  import FieldValues from './FieldValues.svelte';
  import Icon from './Icon.svelte';
  let { data, fields, app, name, days, platform, query, again }: Context & { data: EventNumbers; fields: Field[]; app: App; name: string; again: () => Promise<void> } = $props();
  const METRICS = [['people', 'People', 'Who did it at least once that day.'], ['times', 'Times', 'How often it was done. One person can do it often.']] as const;
  let metric = $state<'people' | 'times'>('people'), tabs = $state<HTMLElement>(), editor: FieldEditor;
  const mine = $derived(fields.filter(f => f.events.includes(name))), mayChange = $derived(app.role !== 'viewer'), shown = $derived(METRICS.find(([id]) => id === metric)!);
  const line = (p: EventPart): Line => p.platform ? { name: PLATFORM[p.platform], color: `var(--${p.platform})`, icon: p.platform, values: p.days[metric] } : { name: 'Everyone', color: 'var(--ink)', values: p.days[metric] };
  const lines = $derived(platform ? data.platforms.filter(p => p.platform === platform).map(line) : [line(data.all), ...(data.platforms.length > 1 ? data.platforms.map(line) : [])]);
  function key(e: KeyboardEvent) { if (e.key !== 'ArrowLeft' && e.key !== 'ArrowRight') return; e.preventDefault(); const i = metric === 'people' ? 1 : 0; metric = METRICS[i][0]; (tabs?.children[i] as HTMLElement).focus(); }
  const example = $derived(`{ "name": ${JSON.stringify(name)}, "props": { ${mine.length ? mine.map(f => `${JSON.stringify(f.key)}: ${f.kind === 'number' ? '12' : f.kind === 'switch' ? 'true' : '"..."'}`).join(', ') : '"format": "pdf"'} } }`);
</script>

{#if !data.all.times}
  <section class="blank"><h2>Nobody did this in these days</h2><p class="soft">Choose more days, or all devices, at the top.</p></section>
{:else}
  <p class="say">{outOf(data.all.people, data.everyone)} people who used {app.name}{platform ? ` on ${PLATFORM[platform]}` : ''} in the last {days} days did this. <code class="soft small">{name}</code></p>
  <section class="card flush" aria-label="Key numbers">
    <div class="kpis two-only" role="tablist" aria-label="Number shown in the chart" bind:this={tabs}>{#each METRICS as [id, title] (id)}<button role="tab" aria-selected={id === metric} aria-controls="chart" tabindex={id === metric ? 0 : -1} onclick={() => (metric = id)} onkeydown={key}><span>{title}</span><strong>{number(data.all[id])}</strong><Delta value={change(data.all[id], data.all.before[id])} /></button>{/each}</div>
    <div class="in" id="chart" role="tabpanel" aria-label={shown[1]}><Chart {lines} days={data.days} label={shown[1]} help={shown[2]} /></div>
    <footer>Today is not over yet.</footer></section>
  <header class="line"><div><h2>Details sent with it</h2><p class="soft small">How many people sent each value, in the last {days} days. Somebody with several values is in several lines.</p></div>{#if mayChange}<button class="button" onclick={() => editor.write()}><Icon name="plus" />Plan a new detail</button>{/if}</header>
  {#if mine.length}<div class="two">{#each mine as f (f.key)}<FieldValues field={f} event={name} {query} edit={mayChange ? () => editor.write(f) : undefined} />{/each}</div>
  {:else}<section class="card"><p class="soft">Nothing yet. An app can send details along, for example the format of an export. They appear here by themselves.</p></section>{/if}
  {#if !platform && data.platforms.length > 1}<section class="card"><header><h2>On which devices?</h2><p class="soft small">Somebody who did it on two devices is in both lines</p></header><Bars total={data.all.people} rows={data.platforms.map(p => ({ name: PLATFORM[p.platform as Platform], note: `${number(p.times)} times`, people: p.people }))} /></section>{/if}
  <section class="card"><details class="more"><summary>For your developer: how to send this with details</summary><pre>{example}</pre>
    <p class="soft small">Text, numbers, and true or false work best. Never send names, email addresses or passwords. {#if fields.some(f => !f.kind)}Planned, but nothing has arrived: {fields.filter(f => !f.kind).map(f => `${nameField(f)} (${f.key})`).join(', ')}. {/if}<a href="/settings/app/?id={app.id}#details">All details of this app</a></p></details></section>
{/if}
<FieldEditor bind:this={editor!} list={fields} reload={again} {app} />
