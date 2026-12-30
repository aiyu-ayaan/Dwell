<script lang="ts">
  import { onMount } from 'svelte';
  import { api, message, type App, type Control, type Kind } from '../lib/api';
  import { download } from '../lib/csv';
  import { keyFor, KIND, number, sayGets } from '../lib/words';
  import { note } from '../lib/toast.svelte';
  import { unsaved } from '../lib/live.svelte';
  import ControlEditor from './ControlEditor.svelte';
  import ValueInput from './ValueInput.svelte';
  import AppTag from './AppTag.svelte';
  import Icon from './Icon.svelte';
  let { apps, every, app, dev }: { apps: App[]; every: App[]; app: App | undefined; dev: boolean } = $props();
  // A control tried out in a development app is copied to the live one, so the editor needs both.
  let other = $state.raw<Control[]>([]);
  const START: Record<Kind, unknown> = { switch: false, number: 0, text: '', json: {} };
  let list = $state<Control[]>(), key = $state(''), error = $state(''), dirty = $state(false);
  let deleted = $state.raw<Control[]>([]);
  let find = $state(''), about = $state(''), unit = $state('');
  let dialog = $state<HTMLDialogElement>(), name = $state(''), kind = $state<Kind>('switch'), value = $state<unknown>(false), problem = $state(''), busy = $state(false);
  // The uses that most apps have, so nobody starts from an empty form.
  const READY: { title: string; text: string; kind: Kind; value: unknown; about: string }[] = [
    { title: 'Maintenance notice', text: 'Tell everyone that you are working on it', kind: 'switch', value: false, about: 'Shows a page that says we are working on it' },
    { title: 'Announcement', text: 'A line of text inside the app', kind: 'text', value: '', about: 'Shown at the top of the app. Empty hides it' },
    { title: 'Lowest allowed version', text: 'Ask people with an old one to update', kind: 'text', value: '', about: 'Apps older than this ask for an update, for example 2.4.0. Empty allows all' },
  ];
  const own = $derived(list?.filter(c => c.app === app?.id) ?? []), open = $derived(own.find(c => c.key === key) ?? own[0]);
  const byAppKey = $derived(new Map((list ?? []).map(c => [`${c.app}:${c.key}`, c])));
  const controlFor = (appId: number, k: string) => byAppKey.get(`${appId}:${k}`);
  $effect(() => { unsaved.text = dirty ? 'Publish or discard your change first' : ''; return () => { unsaved.text = ''; }; });
  const fits = (key: string, name: string) => `${key} ${name}`.toLowerCase().includes(find.trim().toLowerCase());
  const hidden = $derived(own.filter(c => !fits(c.key, c.name)));
  const newKey = $derived(keyFor(name));
  const nameInvalid = $derived(!!name.trim() && !newKey);
  const nameTaken = $derived(!!newKey && own.some(c => c.key === newKey));
  // Controls that most apps have come first.
  const keys = $derived([...new Map((list ?? []).map(c => [c.key, c.name]))].sort((a, b) => (list ?? []).filter(c => c.key === b[0]).length - (list ?? []).filter(c => c.key === a[0]).length));
  const brief = (c: Control) => c.off ? 'Off for everyone' : c.rules.length ? 'Different for some people' : `${sayGets(c, c.unit).slice(0, 40)} for everyone`;

  async function load() { try { [list, other] = await Promise.all([dev, !dev].map(d => api<Control[]>('GET', `/controls${d ? '?dev=true' : ''}`))); error = ''; } catch (e) { error = message(e); } }
  onMount(() => { key = new URLSearchParams(location.search).get('key') ?? ''; load(); });
  // Only for the list at the bottom, so the page works without it.
  $effect(() => {
    const id = app?.id; if (!list || !id) { deleted = []; return; }
    let old = false; api<Control[]>('GET', `/apps/${id}/deleted-controls`).then(d => { if (!old) deleted = d; }, () => { if (!old) deleted = []; });
    return () => { old = true; };
  });
  async function restore(c: Control) {
    busy = true;
    try { await api('POST', `/apps/${c.app}/controls/${c.key}/restore`); await load(); pick(c.key); note('Control is back'); } catch (e) { note(message(e)); }
    busy = false;
  }
  /** What everyone gets now, so a developer can build it into the next version. */
  const values = () => download(`${keyFor(app!.name) || 'controls'}.json`, JSON.stringify(Object.fromEntries(own.filter(c => c.off || !c.built_in).map(c => [c.key, c.off ? false : c.value])), null, 2), 'application/json');
  function pick(next: string) {
    if (dirty) return note('Publish or discard your change first');
    key = next; history.replaceState(null, '', `?app=${app!.id}&key=${next}`);
  }
  function start(from?: (typeof READY)[number]) { name = from?.title ?? ''; about = from?.about ?? ''; unit = ''; kind = from?.kind ?? 'switch'; value = from ? from.value : false; problem = ''; if (!dialog?.open) dialog?.showModal(); }
  async function create(e: SubmitEvent) {
    e.preventDefault();
    if (!newKey) { problem = 'Use some letters from a to z in the name, so developers can write it.'; return; }
    if (nameTaken) { problem = 'This app already has a control with that developer name.'; return; }
    busy = true; problem = '';
    try { await api('POST', `/apps/${app!.id}/controls`, { key: newKey, kind, name, about, unit: kind === 'number' ? unit : '', value }); await load(); dialog?.close(); pick(newKey); note('Control made'); } catch (e) { problem = message(e); }
    busy = false;
  }
</script>

{#if error}<div class="notice bad" role="alert"><p>{error} Your apps are fine, they keep what they last received.</p><button type="button" class="button" onclick={load}>Try again</button></div>{/if}
{#if !list && !error}
  <div class="skeleton" role="status"><span class="sr">Loading controls</span><div class="skel-card skel-hero"><div class="skel-chart"></div></div></div>
{:else if list && !app}
  {#if keys.length}
    <div class="tools"><label class="sr" for="find">Find a control</label><input type="search" id="find" placeholder="Find a control" bind:value={find} />{#if find}<button type="button" class="link" aria-label="Clear search" onclick={() => (find = '')}>Clear</button>{/if}</div>
    <section class="card"><header><h2>Side by side</h2><p class="soft">Each app has its own controls, so a change in one never reaches another. Select a value to change it.</p></header>
      <div class="scroll"><table><thead><tr><th>Control</th>{#each apps as a (a.id)}<th><AppTag app={a} /></th>{/each}</tr></thead>
        <tbody>{#each keys.filter(([k, n]) => fits(k, n)) as [k, n] (k)}<tr><td>{n}<code class="dev">{k}</code></td>{#each apps as a (a.id)}<td>{#if controlFor(a.id, k)}<a href="?app={a.id}&key={k}">{brief(controlFor(a.id, k)!)}</a>{:else}<span class="soft">Not in this app</span>{/if}</td>{/each}</tr>{:else}<tr><td colspan={apps.length + 1} class="soft">Nothing matches.</td></tr>{/each}</tbody></table></div></section>
  {:else}<section class="blank"><h2>No controls yet</h2><p class="soft">{apps.length ? 'A control belongs to one app. Choose the app that you want to change without an update.' : 'Add an app first. Then you can change it here without an update.'}</p>{#if !apps.length}<a class="button main" href="/add/">Add an app</a>{/if}</section>
    {#if apps.length}<section class="card"><header><h2>Your apps</h2></header><ul class="keys">{#each apps as a (a.id)}<li><a href="?app={a.id}"><AppTag app={a} /></a></li>{/each}</ul></section>{/if}{/if}
{:else if list && app}
  {#if !own.length}
    <section class="blank"><h2>No controls yet</h2><p class="soft">A control changes something in {app.name} without an update. For example, it can show or hide a button.</p>{#if app.role !== 'viewer'}<button type="button" class="button main" onclick={() => start()}>Make the first control</button>{/if}</section>
    {#if app.role !== 'viewer'}<section class="card"><header><h2>Or start with one of these</h2></header>{@render ready()}</section>{/if}
    {#if deleted.length}<section class="card">{@render gone()}</section>{/if}
  {:else}
    <div class="split">
      <section class="card" aria-label="Controls of {app.name}">
        <div class="with-button"><label class="sr" for="find">Find a control</label><input type="search" id="find" placeholder="Find a control" bind:value={find} />{#if find}<button type="button" class="link" aria-label="Clear search" onclick={() => (find = '')}>Clear</button>{/if}</div>
        {#if hidden.length === own.length}<p class="soft small" role="status">Nothing matches.</p>{/if}
        <ul class="keys">{#each own.filter(c => !hidden.includes(c)) as c (c.key)}<li><button type="button" aria-current={c === open ? 'true' : undefined} onclick={() => pick(c.key)}><span>{c.name}</span><small>{brief(c)}</small></button></li>{/each}</ul>
        {#if app.role !== 'viewer'}<button type="button" class="button" onclick={() => start()}><Icon name="plus" />New control</button>{/if}
        <button type="button" class="button" onclick={values}>Values for your developer</button><p class="soft small">A file with what everyone gets now, to build into the next version of {app.name}.</p>
        {#if deleted.length}{@render gone()}{/if}
      </section>
      {#key open.key + open.version}<ControlEditor control={open} {app} apps={every} all={[...list!, ...other]} bind:dirty saved={load} />{/key}
    </div>
  {/if}
{/if}
{#snippet gone()}<details class="more"><summary>Deleted controls ({number(deleted.length)})</summary><ul class="rows">{#each deleted as c (c.key)}<li class="line"><div><p>{c.name}</p><code class="dev">{c.key}</code></div>{#if app?.role !== 'viewer'}<button type="button" class="button" disabled={busy || dirty} aria-label="Bring back {c.name}" onclick={() => restore(c)}>Bring back</button>{/if}</li>{/each}</ul></details>{/snippet}
{#snippet ready()}<div class="choices">{#each READY.filter(r => !own.some(c => c.key === keyFor(r.title))) as r (r.title)}<button type="button" class="choice" onclick={() => start(r)}><span><strong>{r.title}</strong><small>{r.text}</small></span></button>{/each}</div>{/snippet}
{#if app}
  <dialog bind:this={dialog} aria-labelledby="new-title"><form method="post" onsubmit={create}>
    <h2 id="new-title">New control for {app.name}</h2>
    {#if own.length && READY.some(r => !own.some(c => c.key === keyFor(r.title)))}<details class="more"><summary>Start with a ready-made one</summary>{@render ready()}</details>{/if}
    <div class="field"><label for="new-name">What does it change?</label><input id="new-name" bind:value={name} required maxlength="100" placeholder="For example: Export to PDF" aria-invalid={nameInvalid || nameTaken ? 'true' : undefined} aria-describedby={nameInvalid || nameTaken ? 'new-help new-error' : 'new-help'} /><small id="new-help">{#if newKey}Developers call it <code>{newKey}</code>. {/if}A developer connects it to the app once. After that you change it here.</small></div>
    <div class="field"><label for="new-kind">What do you want to choose?</label><select id="new-kind" bind:value={kind} onchange={() => (value = START[kind])}>{#each Object.entries(KIND) as [id, text] (id)}<option value={id}>{text}</option>{/each}</select></div>
    {#if kind === 'number'}<div class="field"><label for="new-unit">Unit, if there is one</label><input id="new-unit" bind:value={unit} maxlength="20" placeholder="For example: MB" autocomplete="off" /></div>{/if}
    <div class="field"><span class="label">What should everyone get at first?</span>{#key kind}<ValueInput {kind} bind:value label="What should everyone get at first?" />{/key}</div>
    <div class="field"><label for="new-about">A note for your team</label><input id="new-about" bind:value={about} maxlength="300" placeholder="What changes for people?" autocomplete="off" /></div>
    <p id="new-error" class="bad" role="alert" hidden={!problem && !nameInvalid && !nameTaken}>{nameInvalid ? 'Use some letters from a to z in the name, so developers can write it.' : nameTaken ? 'This app already has a control with that developer name.' : problem}</p>
    <div class="actions"><button type="button" class="button" onclick={() => dialog?.close()}>Cancel</button><button type="submit" class="button main" disabled={busy || nameInvalid || nameTaken || value === undefined || value === null}>Make control</button></div>
  </form></dialog>
{/if}
