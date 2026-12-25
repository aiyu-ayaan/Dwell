<!-- How many people get through chosen steps in this order. -->
<script lang="ts">
  import type { App } from '../lib/api';
  import { sayEvent } from '../lib/words';
  import Bars from './Bars.svelte';
  import Counted from './Counted.svelte';
  import Icon from './Icon.svelte';
  import Load from './Load.svelte';
  let { app, names, query }: { app: App; names: string[]; query: string } = $props();
  const LIMITS = [[1, '1 hour'], [24, '1 day'], [168, '7 days'], [720, '30 days']] as const;
  // svelte-ignore state_referenced_locally -- only the start, then the person chooses
  let steps = $state(names.slice(0, 3)), hours = $state(168);
  const path = $derived(`/reports/funnel?${query}&${new URLSearchParams({ hours: String(hours), steps: JSON.stringify(steps) })}`);
  /** The step before which most people stop. */
  const worst = (n: number[]) => n.slice(1).reduce((best, v, i) => n[i] - v > n[best] - n[best + 1] ? i : best, 0) + 1;
</script>

<section class="card"><header><p class="soft small">Choose what people should do one after the other. You see how many get through all of it.</p></header>
  <ol class="steps-row">{#each steps as _, i (i)}<li><label class="sr" for="step-{app.id}-{i}">Step {i + 1}</label><select id="step-{app.id}-{i}" bind:value={steps[i]}>{#each names as n (n)}<option value={n}>{sayEvent(n, app)}</option>{/each}</select>{#if steps.length > 2}<button type="button" class="link" aria-label="Remove step {i + 1}" onclick={() => steps.splice(i, 1)}><Icon name="close" /></button>{/if}</li>{/each}
    {#if steps.length < 5}<li class="plain"><button type="button" class="button" onclick={() => steps.push(names.find(n => !steps.includes(n)) ?? names[0])}><Icon name="plus" />Add a step</button></li>{/if}</ol>
  <label class="with">Within <select bind:value={hours}>{#each LIMITS as [h, name] (h)}<option value={h}>{name}</option>{/each}</select></label>
  <Load {path} small>{#snippet children(n: number[])}
    {#if n[0]}<Bars total={n[0]} rows={n.map((people, i) => ({ name: sayEvent(steps[i] ?? '', app), people }))} />
      <footer>{Math.round(n[n.length - 1] / n[0] * 100)} of 100 people finish.{#if n[n.length - 1] < n[0]}{" "}Most stop before “{sayEvent(steps[worst(n)] ?? '', app)}”.{/if}</footer>
    {:else}<p class="soft">Nobody did the first step in these days.</p>{/if}{/snippet}</Load><Counted of={['funnel']} /></section>
