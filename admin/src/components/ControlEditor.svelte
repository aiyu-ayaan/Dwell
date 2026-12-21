<script lang="ts">
  import { api, message, type App, type Control, type Platform, type Rule, type Setting } from '../lib/api';
  import type { Context } from './Shell.svelte';
  import { idle, number, PLATFORM, rulesFor, sayGets, sayRule, uncounted, when } from '../lib/words';
  import { copy as clip, note } from '../lib/toast.svelte';
  import ValueInput from './ValueInput.svelte';
  import LineMore from './LineMore.svelte';
  import Confirm from './Confirm.svelte';
  import Icon from './Icon.svelte';
  import Plat from './Plat.svelte';
  let { control, app, apps, all, dirty = $bindable(false), saved }: { control: Control; app: App; apps: Context['apps']; /** Of every app. */ all: Control[]; dirty?: boolean; saved: () => Promise<void> } = $props();
  type Past = { id: number; at: string; by: string | null; setting: Setting };
  const setting = (c: Setting): Setting => ({ name: c.name, about: c.about ?? '', unit: c.unit ?? '', value: c.value, rules: c.rules, off: c.off, share_group: c.share_group, built_in: c.built_in });
  // svelte-ignore state_referenced_locally -- the parent makes a new editor for another control or version
  const before = JSON.stringify(setting(control)), path = `/apps/${control.app}/controls/${control.key}`;
  let draft = $state<Setting>(JSON.parse(before)), error = $state(''), busy = $state(false), confirm: Confirm;
  let ids = $state<number[]>([]), nextId = 0; // rules have no ID of their own, and inputs must move with their rule
  ids = JSON.parse(before).rules.map(() => nextId++);
  const canChange = $derived(app.role !== 'viewer');
  const nameBlank = $derived(!draft.name.trim());
  const linesComplete = $derived(draft.rules.every(r => r.percent !== null && r.percent >= 0 && r.percent <= 100 && r.details.every(d => d.name && d.values.length)));
  const valuesComplete = $derived([draft.value, ...draft.rules.map(r => r.value)].every(v => (v !== undefined && v !== null && !Number.isNaN(v)) || (control.kind === 'json' && v === null)));
  const complete = $derived(!nameBlank && valuesComplete && linesComplete);
  $effect(() => { dirty = JSON.stringify(draft) !== before; });
  $effect(() => () => { dirty = false; });

  async function save(next: Setting, text: string) {
    busy = true; error = '';
    try { await api('PUT', path, { version: control.version, ...next }); note(text); await saved(); } catch (e) { error = message(e); }
    busy = false;
  }
  function discard() { draft = JSON.parse(before); ids = draft.rules.map(() => nextId++); error = ''; }
  function add() { ids.push(nextId++); draft.rules.push({ platforms: [], from: null, below: null, countries: [], languages: [], systems: [], system_from: null, system_below: null, starts: null, ends: null, details: [], percent: 100, value: control.kind === 'switch' ? !draft.value : $state.snapshot(draft.value), built_in: false }); }
  function drop(i: number) { ids.splice(i, 1); draft.rules.splice(i, 1); }
  function move(i: number, by: number) { for (const list of [ids, draft.rules] as unknown[][]) { const [x] = list.splice(i, 1); list.splice(i + by, 0, x); } }
  function device(r: Rule, p: Platform, on: boolean) {
    r.platforms = app.platforms.filter(q => q === p ? on : r.platforms.includes(q));
    if (!versions(r)) r.from = r.below = null;
  }
  // Web 5.1 and Android 2.3 have nothing to do with each other.
  const versions = (r: Rule) => r.platforms.length === 1 || app.platforms.length === 1;
  /** The value stays saved below the choice, so it has to be one that fits. */
  function builtIn(x: Rule | Setting, on: boolean) { if (on && (x.value === undefined || x.value === null && control.kind !== 'json')) x.value = control.value; x.built_in = on; }
  const groups = $derived([...new Set(all.filter(c => c.app === app.id && c.key !== control.key && c.share_group).map(c => c.share_group))]);
  // Who gets what, counted by the server with the same rules that apps get.
  type Gets = { platform: Platform; value: unknown; built_in: boolean; people: number | null };
  let gets = $state.raw<Gets[]>(), getsError = $state('');
  $effect(() => {
    const body = $state.snapshot(draft); if (!complete) return;
    let old = false; const t = setTimeout(async () => { try { const next = await api<Gets[]>('POST', `${path}/preview`, body); if (!old) { gets = next; getsError = ''; } } catch (e) { if (!old) getsError = message(e); } }, 300);
    return () => { old = true; clearTimeout(t); };
  });
  const on = (p: Platform) => gets?.filter(g => g.platform === p) ?? [];
  const share = (g: Gets) => { const sum = on(g.platform).reduce((n, x) => n + (x.people ?? 0), 0); return sum ? (g.people ?? 0) / sum * 100 : 0; };

  let copying = $state<HTMLDialogElement>(), target = $state(0), problem = $state('');
  const others = $derived(apps.filter(a => a.id !== app.id && a.role !== 'viewer')), goal = $derived(others.find(a => a.id === target)), there = $derived(all.find(c => c.app === target && c.key === control.key));
  const lines = $derived(goal ? rulesFor(control.rules, goal.platforms) : []);
  async function copy(e: SubmitEvent) {
    e.preventDefault(); busy = true; problem = '';
    const next = { ...setting(control), rules: lines };
    try { if (there) await api('PUT', `/apps/${target}/controls/${control.key}`, { version: there.version, ...next }); else await api('POST', `/apps/${target}/controls`, { key: control.key, kind: control.kind, ...next }); copying?.close(); note(`Copied to ${goal!.name}`); await saved(); } catch (e) { problem = message(e); }
    busy = false;
  }
  const details = $derived([...new Set(control.rules.flatMap(r => r.details.map(d => d.name)))]);
  // See contract/README.md. The value behind ?? is the one that is built into the app.
  const code = $derived(`const answer = await fetch('${location.origin}/v1/config', {
  method: 'POST', headers: { 'x-app-key': KEY, 'content-type': 'application/json' },
  body: JSON.stringify({ install: INSTALL_ID, platform: '${app.platforms[0]}', version: APP_VERSION${app.platforms[0] === 'web' ? ', language: navigator.language' : ''}${details.length ? `, details: { ${details.map(d => `${/^[a-z_$][\w$]*$/i.test(d) ? d : JSON.stringify(d)}: …`).join(', ')} }` : ''} }),
});
const { values } = await answer.json();
const ${control.key.replace(/_+(\w?)/g, (_, c: string) => c.toUpperCase())} = values.${control.key} ?? ${JSON.stringify(control.value)};`);
  const remove = () => confirm.show({ title: `Delete “${control.name}”`, type: control.key, text: `This deletes the control from ${app.name}:`, lost: [`${app.name} then uses the value that is built into it, for everyone`, 'You can bring the control back later, with its lines and its history', 'Other apps keep their own'], yes: 'Delete this control', undo: true, act: async () => { await api('DELETE', path); note('Control deleted'); await saved(); } });
</script>

<div class="stack">
  <section class="card"><header class="line"><div><h2>{control.name}</h2>{#if control.about}<p class="soft small">{control.about}</p>{/if}<code class="dev">{control.key}</code></div>
      {#if canChange}<div class="actions">{#if others.length}<button type="button" class="button" disabled={dirty} onclick={() => { target = others[0].id; problem = ''; copying?.showModal(); }}>Copy to another app</button>{/if}{#if control.kind === 'switch' && !control.off}<button type="button" class="button danger" disabled={busy || dirty} onclick={() => save({ ...setting(control), off: true }, 'Off for everyone')}>Switch off for everyone</button>{/if}<button type="button" class="button danger" disabled={busy} onclick={remove}>Delete</button></div>{/if}</header>
    {#if control.off}<div class="notice"><p><strong>Off for everyone.</strong> What is set below stays saved, but is not used.</p>{#if canChange}<button type="button" class="button" disabled={busy || dirty} onclick={() => save({ ...setting(control), off: false }, 'On again, as before')}>Switch on again</button>{/if}</div>{/if}
    <p class="soft">{draft.rules.length ? 'Dwell reads this from top to bottom. The first line that fits a person counts.' : 'Everyone gets the same.'}</p>
    <ol class="rules">
      {#each draft.rules as r, i (ids[i])}
        <li><fieldset disabled={!canChange}><legend>{sayRule(r)}</legend>
          <div class="fields">
            {#if app.platforms.length > 1}<div class="field"><span class="label">Devices</span><div class="checks">{#each app.platforms as p (p)}<label><input type="checkbox" checked={r.platforms.includes(p)} onchange={e => device(r, p, e.currentTarget.checked)} />{PLATFORM[p]}</label>{/each}</div><small>None chosen means all.</small></div>{/if}
            {#if versions(r)}<div class="pair"><label class="field"><span class="label">From version</span><input type="text" placeholder="Any" value={r.from ?? ''} onchange={e => (r.from = e.currentTarget.value.trim() || null)} /></label><label class="field"><span class="label">Before version</span><input type="text" placeholder="Any" value={r.below ?? ''} onchange={e => (r.below = e.currentTarget.value.trim() || null)} /></label></div>{/if}
            <label class="field"><span class="label">Countries</span><input type="text" placeholder="All" value={r.countries.join(', ')} onchange={e => (r.countries = e.currentTarget.value.toUpperCase().split(/[\s,;]+/).filter(Boolean))} /><small>Two letters each, for example DE, IN.</small></label>
            <div class="field"><span class="label">Share of people in percent</span><div class="share-of"><input type="range" aria-label="Share of people" min="0" max="100" step="1" value={r.percent ?? 0} oninput={e => (r.percent = e.currentTarget.valueAsNumber)} /><input type="number" aria-label="Share of people in percent" min="0" max="100" step="any" aria-invalid={r.percent === null || r.percent < 0 || r.percent > 100 || undefined} bind:value={r.percent} /></div></div>
            <div class="field"><span class="label">They get</span>{@render gives(r, 'They get')}</div>
          </div><LineMore bind:rule={draft.rules[i]} /></fieldset>
          {#if idle(draft.rules, i)}<p class="soft small" role="status">{idle(draft.rules, i)}</p>{/if}
          {#if canChange}<div class="actions"><button type="button" class="button icon-only" aria-label="Move line up" disabled={i === 0} onclick={() => move(i, -1)}><Icon name="up" /></button><button type="button" class="button icon-only" aria-label="Move line down" disabled={i === draft.rules.length - 1} onclick={() => move(i, 1)}><Icon name="down" /></button><button type="button" class="button danger" onclick={() => drop(i)}>Remove line</button></div>{/if}</li>
      {/each}
      <li><div class="field"><span class="label">{draft.rules.length ? 'Everyone else gets' : 'Everyone gets'}</span>{@render gives(draft, 'Everyone else gets')}</div></li>
    </ol>
    {#if canChange}<details class="more" open={nameBlank}><summary>Name and description</summary><div class="fields">
      <label class="field"><span class="label">Name</span><input type="text" maxlength="100" required aria-invalid={nameBlank ? 'true' : undefined} aria-describedby={nameBlank ? 'ctrl-name-err' : undefined} bind:value={draft.name} />{#if nameBlank}<small id="ctrl-name-err" class="bad" role="alert">Enter a name for this control.</small>{/if}</label>
      <label class="field"><span class="label">What does it do?</span><input type="text" maxlength="300" placeholder="For the rest of your team" bind:value={draft.about} /></label>
      {#if control.kind === 'number'}<label class="field"><span class="label">Unit</span><input type="text" maxlength="20" placeholder="For example: MB" bind:value={draft.unit} /></label>{/if}
      {#if draft.share_group || draft.rules.some(r => r.percent < 100)}<label class="field"><span class="label">Same people as</span><input type="text" maxlength="60" list="groups" placeholder="Only this control" value={draft.share_group} onchange={e => (draft.share_group = e.currentTarget.value.trim())} /><small>Controls with the same word here give their shares to the same people. A new word picks new people.</small></label><datalist id="groups">{#each groups as g (g)}<option value={g}></option>{/each}</datalist>{/if}</div></details>{/if}
    {#if canChange}<div><button type="button" class="button" onclick={add}><Icon name="plus" />Add a line for some people</button></div>{/if}
  </section>
  {#if error}<p class="bad" role="alert">{error}</p>{/if}
  {#if dirty}<div class="savebar" role="region" aria-label="Unsaved changes"><span><strong>Not published yet</strong><br /><small class="soft">{!complete ? 'Finish the highlighted fields above before publishing.' : `Only ${app.name} changes. Apps get it the next time they ask.`}</small></span><div class="actions"><button type="button" class="button" disabled={busy} onclick={discard}>Discard</button><button type="button" class="button main" disabled={busy || !complete} aria-busy={busy} onclick={() => save(draft, 'Published')}>{busy ? 'Publishing…' : 'Publish'}</button></div></div>{/if}
  <section class="card"><header><h2>Who sees this?</h2><p class="soft small" aria-live="polite">{dirty ? 'After you publish' : 'Now'}, counted from devices in the last 30 days</p></header>
    {#if draft.rules.some(uncounted)}<p class="soft small">Lines about a language, a system or something the app knows are left out here. Apps say this only when they ask for their controls, and Dwell does not keep it.</p>{/if}
    {#if getsError}<p class="bad" role="alert">{getsError}</p>{:else if gets}
      <div class="gets">{#each app.platforms as p (p)}<div style:--c="var(--{p})"><Plat on={p} />
        {#if on(p).length}<ul>{#each on(p).slice(0, 5) as g, i (i)}<li><span class="share" aria-hidden="true"><i style:width="{share(g)}%"></i></span><strong>{sayGets(g, draft.unit).slice(0, 40)}</strong><span class="soft">{g.people === null ? 'Fewer than 10' : number(g.people)}</span><span class="soft">{g.people === null ? '' : `${Math.round(share(g))}%`}</span></li>{/each}</ul>{:else}<span class="soft">Nobody yet</span>{/if}</div>{/each}</div>
    {:else}<div class="skeleton-inline" role="status"><span class="sr">Counting</span><span class="skel-bar skel-w-lg"></span><span class="skel-bar skel-w-md"></span></div>{/if}</section>
  <section class="card"><details class="more"><summary>For your developer: read this control in the app</summary><!-- svelte-ignore a11y_no_noninteractive_tabindex --><pre tabindex="0">{code}</pre><p class="soft small">Keep the last answer on the device, and start without waiting for a new one. A change arrives within about 10 seconds after the app asks. The key is in <a href="/settings/app/?id={app.id}">the settings of {app.name}</a>.</p><button type="button" class="button" onclick={() => clip(code)}>Copy the code</button></details></section>
  <section class="card"><header><h2>History</h2></header>
    {#await api<Past[]>('GET', `${path}/history`)}<div class="skeleton-inline" role="status"><span class="sr">Loading history</span><span class="skel-bar skel-w-full"></span><span class="skel-bar skel-w-lg"></span></div>{:then past}
      <ul class="rows">{#each past as h, i (h.id)}<li class="line"><div><p>{h.setting.off ? 'Off for everyone' : [...h.setting.rules.map(r => `${sayRule(r)}: ${sayGets(r, h.setting.unit)}`), `${h.setting.rules.length ? 'everyone else' : 'Everyone'}: ${sayGets(h.setting, h.setting.unit)}`].join('. ')}</p><span class="soft small">{h.by ?? 'Somebody who left'}, {when(h.at)}{i ? '' : ', now'}</span></div>{#if i && canChange}<button type="button" class="button" disabled={busy || dirty} onclick={() => save(setting(h.setting), 'Back to the older setting')}>Use this again</button>{/if}</li>{/each}</ul>
    {:catch e}<p class="bad" role="alert">{message(e)}</p>{/await}</section>
</div>
{#snippet gives(x: Rule | Setting, label: string)}
  {#if !x.built_in}<ValueInput kind={control.kind} bind:value={x.value} {label} disabled={!canChange} />{/if}
  <div class="checks"><label><input type="checkbox" disabled={!canChange} checked={x.built_in} onchange={e => builtIn(x, e.currentTarget.checked)} />The value built into the app</label></div>
{/snippet}
<Confirm bind:this={confirm!} />
<dialog bind:this={copying} aria-labelledby="copy-title"><form method="post" onsubmit={copy}><h2 id="copy-title">Copy “{control.name}” to another app</h2>
  <div class="field"><label for="copy-to">App</label><select id="copy-to" bind:value={target}>{#each others as a (a.id)}<option value={a.id}>{a.name}</option>{/each}</select></div>
  {#if goal}<p class="soft">{there ? `${goal.name} already has this control. Its value and lines are replaced, and its history keeps the old ones.` : `${goal.name} gets this control as it is now. After that, each app keeps its own.`}{lines.length < control.rules.length ? ` ${control.rules.length - lines.length} of ${control.rules.length} lines are left out, because they are for devices that ${goal.name} does not have.` : ''}</p>{/if}
  {#if there && there.kind !== control.kind}<p class="bad">There it is another kind of control, so it cannot be replaced.</p>{/if}
  <p class="bad" role="alert" hidden={!problem}>{problem}</p>
  <div class="actions"><button type="button" class="button" onclick={() => copying?.close()}>Cancel</button><button class="button main" disabled={busy || !!there && there.kind !== control.kind}>{there ? 'Replace' : 'Copy'}</button></div></form></dialog>

<style>
  .share-of { display: grid; grid-template-columns: minmax(0, 1fr) 6rem; gap: .75rem; align-items: center; }
</style>
