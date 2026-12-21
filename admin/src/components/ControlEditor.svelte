<script lang="ts">
  import { api, message, type App, type Control, type Platform, type Rule, type Setting } from '../lib/api';
  import { PLATFORM, say, sayRule, when } from '../lib/words';
  import { note } from '../lib/toast.svelte';
  import ValueInput from './ValueInput.svelte';
  import Confirm from './Confirm.svelte';
  import Icon from './Icon.svelte';
  let { control, app, dirty = $bindable(false), saved }: { control: Control; app: App; dirty?: boolean; saved: () => Promise<void> } = $props();
  type Past = { id: number; at: string; by: string | null; setting: Setting };
  const setting = (c: Setting): Setting => ({ name: c.name, value: c.value, rules: c.rules, off: c.off });
  // svelte-ignore state_referenced_locally -- the parent makes a new editor for another control or version
  const before = JSON.stringify(setting(control)), path = `/apps/${control.app}/controls/${control.key}`;
  let draft = $state<Setting>(JSON.parse(before)), error = $state(''), busy = $state(false), confirm: Confirm;
  let ids = $state<number[]>([]), nextId = 0; // rules have no ID of their own, and inputs must move with their rule
  ids = JSON.parse(before).rules.map(() => nextId++);
  const canChange = $derived(app.role !== 'viewer');
  const complete = $derived([draft.value, ...draft.rules.map(r => r.value)].every(v => v !== undefined && v !== null || control.kind === 'json' && v === null));
  $effect(() => { dirty = JSON.stringify(draft) !== before; });
  $effect(() => () => { dirty = false; });

  async function save(next: Setting, text: string) {
    busy = true; error = '';
    try { await api('PUT', path, { version: control.version, ...next }); note(text); await saved(); } catch (e) { error = message(e); }
    busy = false;
  }
  function discard() { draft = JSON.parse(before); ids = draft.rules.map(() => nextId++); error = ''; }
  function add() { ids.push(nextId++); draft.rules.push({ platforms: [], from: null, below: null, countries: [], percent: 100, value: control.kind === 'switch' ? !draft.value : $state.snapshot(draft.value) }); }
  function drop(i: number) { ids.splice(i, 1); draft.rules.splice(i, 1); }
  function move(i: number, by: number) { for (const list of [ids, draft.rules] as unknown[][]) { const [x] = list.splice(i, 1); list.splice(i + by, 0, x); } }
  function device(r: Rule, p: Platform, on: boolean) {
    r.platforms = app.platforms.filter(q => q === p ? on : r.platforms.includes(q));
    if (!versions(r)) r.from = r.below = null;
  }
  // Web 5.1 and Android 2.3 have nothing to do with each other.
  const versions = (r: Rule) => r.platforms.length === 1 || app.platforms.length === 1;
  const remove = () => confirm.show({ title: `Delete “${control.name}”?`, text: `${app.name} then uses the value that is built into it. The history is deleted too.`, yes: 'Delete', act: async () => { await api('DELETE', path); note('Control deleted'); await saved(); } });
</script>

<div class="stack">
  <section class="card"><header class="line"><div><h2>{control.name}</h2><code class="dev">{control.key}</code></div>
      {#if canChange}<div class="actions">{#if control.kind === 'switch' && !control.off}<button class="button danger" disabled={busy || dirty} onclick={() => save({ ...setting(control), off: true }, 'Off for everyone')}>Switch off for everyone</button>{/if}<button class="button danger" disabled={busy} onclick={remove}>Delete</button></div>{/if}</header>
    {#if control.off}<div class="notice"><p><strong>Off for everyone.</strong> What is set below stays saved, but is not used.</p>{#if canChange}<button class="button" disabled={busy || dirty} onclick={() => save({ ...setting(control), off: false }, 'On again, as before')}>Switch on again</button>{/if}</div>{/if}
    <p class="soft">{draft.rules.length ? 'Dwell reads this from top to bottom. The first line that fits a person counts.' : 'Everyone gets the same.'}</p>
    <ol class="rules">
      {#each draft.rules as r, i (ids[i])}
        <li><fieldset disabled={!canChange}><legend>{sayRule(r)}</legend>
          <div class="fields">
            {#if app.platforms.length > 1}<div class="field"><span class="label">Devices</span><div class="checks">{#each app.platforms as p (p)}<label><input type="checkbox" checked={r.platforms.includes(p)} onchange={e => device(r, p, e.currentTarget.checked)} />{PLATFORM[p]}</label>{/each}</div><small>None chosen means all.</small></div>{/if}
            {#if versions(r)}<div class="pair"><label class="field"><span class="label">From version</span><input type="text" placeholder="Any" value={r.from ?? ''} onchange={e => (r.from = e.currentTarget.value.trim() || null)} /></label><label class="field"><span class="label">Before version</span><input type="text" placeholder="Any" value={r.below ?? ''} onchange={e => (r.below = e.currentTarget.value.trim() || null)} /></label></div>{/if}
            <label class="field"><span class="label">Countries</span><input type="text" placeholder="All" value={r.countries.join(', ')} onchange={e => (r.countries = e.currentTarget.value.toUpperCase().split(/[\s,;]+/).filter(Boolean))} /><small>Two letters each, for example DE, IN.</small></label>
            <label class="field"><span class="label">Share of people: {r.percent}%</span><input type="range" min="0" max="100" step="5" bind:value={r.percent} /></label>
            <div class="field"><span class="label">They get</span><ValueInput kind={control.kind} bind:value={r.value} label="They get" /></div>
          </div></fieldset>
          {#if canChange}<div class="actions"><button class="button icon-only" aria-label="Move up" disabled={i === 0} onclick={() => move(i, -1)}><Icon name="up" /></button><button class="button icon-only" aria-label="Move down" disabled={i === draft.rules.length - 1} onclick={() => move(i, 1)}><Icon name="down" /></button><button class="button danger" onclick={() => drop(i)}>Remove line</button></div>{/if}</li>
      {/each}
      <li><div class="field"><span class="label">{draft.rules.length ? 'Everyone else gets' : 'Everyone gets'}</span><ValueInput kind={control.kind} bind:value={draft.value} label="Everyone else gets" disabled={!canChange} /></div></li>
    </ol>
    {#if canChange}<div><button class="button" onclick={add}><Icon name="plus" />Add a line for some people</button></div>{/if}
  </section>
  {#if error}<p class="bad" role="alert">{error}</p>{/if}
  {#if dirty}<div class="savebar"><span><strong>Not published yet</strong><br /><small class="soft">Only {app.name} changes. Apps get it the next time they ask.</small></span><div class="actions"><button class="button" onclick={discard}>Discard</button><button class="button main" disabled={busy || !complete} onclick={() => save(draft, 'Published')}>Publish</button></div></div>{/if}
  <section class="card"><header><h2>History</h2></header>
    {#await api<Past[]>('GET', `${path}/history`)}<p class="soft">Loading</p>{:then past}
      <ul class="rows">{#each past as h, i (h.id)}<li class="line"><div><p>{h.setting.off ? 'Off for everyone' : [...h.setting.rules.map(r => `${sayRule(r)}: ${say(r.value)}`), `${h.setting.rules.length ? 'everyone else' : 'Everyone'}: ${say(h.setting.value)}`].join('. ')}</p><span class="soft small">{h.by ?? 'Somebody who left'}, {when(h.at)}{i ? '' : ', now'}</span></div>{#if i && canChange}<button class="button" disabled={busy || dirty} onclick={() => save(setting(h.setting), 'Back to the older setting')}>Use this again</button>{/if}</li>{/each}</ul>
    {:catch e}<p class="bad" role="alert">{message(e)}</p>{/await}</section>
</div>
<Confirm bind:this={confirm!} />
