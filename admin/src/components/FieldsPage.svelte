<!-- The fields of one app: found in what arrives, or described before the app sends them. -->
<script lang="ts">
  import { onMount } from 'svelte';
  import { api, message, type App, type Field, type FieldNumbers, type Platform } from '../lib/api';
  import { csv, download } from '../lib/csv';
  import { copy, note } from '../lib/toast.svelte';
  import { decimal, FIELD_KIND, keyFor, nameField, number, sayEvent, sayField } from '../lib/words';
  import Bars from './Bars.svelte';
  import Confirm from './Confirm.svelte';
  import Icon from './Icon.svelte';
  import Load from './Load.svelte';
  let { list, reload, app, days, platform }: { list: Field[]; reload: () => Promise<void>; app: App; days: number; platform: Platform | undefined } = $props();
  let key = $state(''), event = $state(''), find = $state(''), all = $state(false), confirm: Confirm;
  const open = $derived(list.find(f => f.key === key) ?? list[0]), mayChange = $derived(app.role !== 'viewer');
  const shown = $derived(list.filter(f => `${f.key} ${nameField(f)}`.toLowerCase().includes(find.trim().toLowerCase())));
  // Without the event if this field does not come with it.
  const only = $derived(open?.events.includes(event) ? event : '');
  const path = $derived(open && `/reports/field?${new URLSearchParams({ app: String(app.id), days: String(days), key: open.key, ...(platform && { platform }), ...(only && { event: only }) })}`);
  onMount(() => { key = new URLSearchParams(location.hash.slice(1)).get('field') ?? ''; });
  function pick(next: string) { key = next; event = ''; all = false; history.replaceState(null, '', `${location.pathname}${location.search}#${new URLSearchParams({ field: next })}`); }

  let dialog = $state<HTMLDialogElement>(), edited = $state.raw<Field>(), name = $state(''), about = $state(''), unit = $state(''), problem = $state(''), busy = $state(false);
  const newKey = $derived(edited?.key ?? keyFor(name)), taken = $derived(!edited && list.some(f => f.key === newKey));
  function write(f?: Field) { edited = f; name = f ? nameField(f) : ''; about = f?.about ?? ''; unit = f?.unit ?? ''; problem = ''; dialog?.showModal(); }
  async function save(e: SubmitEvent) {
    e.preventDefault();
    if (!newKey) { problem = 'Use some letters from a to z in the name, so developers can write it.'; return; }
    busy = true; problem = '';
    const to = newKey;
    try { await api('PUT', `/apps/${app.id}/fields/${encodeURIComponent(to)}`, { name, about, unit }); await reload(); dialog?.close(); pick(to); note('Saved'); } catch (e) { problem = message(e); }
    busy = false;
  }
  const forget = (f: Field) => confirm.show({ title: `Remove the description of “${nameField(f)}”?`, yes: 'Remove description', text: f.people ? `The numbers stay. The field is then called ${sayEvent(f.key)} again.` : 'Nothing has arrived for this field, so it leaves the list.', act: async () => { await api('DELETE', `/apps/${app.id}/fields/${encodeURIComponent(f.key)}`); await reload(); note('Description removed'); } });
  const example = (f: Field) => `"props": { ${JSON.stringify(f.key)}: ${f.kind === 'number' ? '12' : f.kind === 'switch' ? 'true' : '"..."'} }`;
  const sheet = (f: Field, n: FieldNumbers) => download(`dwell-field-${keyFor(f.key) || 'values'}.csv`, csv([[nameField(f), 'People', 'Times'], ...n.values.map(v => [sayField(v.value), v.people, v.times])]));
</script>

{#if !open}
  <section class="blank"><span class="sign"><Icon name="fields" /></span><h2>No custom fields yet</h2><p class="soft">When {app.name} sends a detail with something people do, it appears here by itself. You can also name a field first and give your developer the line of code.</p>{#if mayChange}<button class="button main" onclick={() => write()}>Add the first field</button>{/if}</section>
{:else}
  <div class="split">
    <section class="card" aria-label="Custom fields of {app.name}">
      <label class="sr" for="find">Find a field</label><input type="search" id="find" placeholder="Find a field" bind:value={find} />
      {#if !shown.length}<p class="soft small">Nothing matches.</p>{/if}
      <ul class="keys">{#each shown as f (f.key)}<li><button aria-current={f === open ? 'true' : undefined} onclick={() => pick(f.key)}><span>{nameField(f)}</span><small>{f.kind ? FIELD_KIND[f.kind] : 'Nothing has arrived'}</small></button></li>{/each}</ul>
      {#if mayChange}<button class="button" onclick={() => write()}><Icon name="plus" />New field</button>{/if}
    </section>
    <div class="stack">
      <section class="card"><header class="line"><div><h2>{nameField(open)}</h2>{#if open.about}<p class="soft small">{open.about}</p>{/if}<code class="dev">{open.key}</code></div>
          {#if mayChange}<div class="actions"><button class="button" onclick={() => write(open)}>{open.described ? 'Edit' : 'Name it'}</button>{#if open.described}<button class="button danger" onclick={() => forget(open)}>Remove description</button>{/if}</div>{/if}</header>
        {#if open.kind}
          <label class="with">Sent with <select value={only} onchange={e => (event = e.currentTarget.value)}><option value="">everything</option>{#each open.events as e (e)}<option value={e}>{sayEvent(e)}</option>{/each}</select></label>
          <Load {path} small>{#snippet children(n: FieldNumbers)}
            {#if n.times}
              <dl class="defs"><div><dt>People</dt><dd>{number(n.people)}<small>sent it at least once</small></dd></div><div><dt>Times</dt><dd>{number(n.times)}<small>it was sent</small></dd></div><div><dt>Different values</dt><dd>{number(n.different)}</dd></div></dl>
              {#if n.numbers}<dl class="defs">{#each [['Typical', n.numbers.typical, 'half are lower'], ['Average', n.numbers.average, 'a few large ones raise it'], ['Lowest', n.numbers.low, ''], ['Highest', n.numbers.high, ''], ['Together', n.numbers.total, 'all added up']] as const as [title, value, text] (title)}<div><dt>{title}</dt><dd>{decimal(value)}{open.unit ? ` ${open.unit}` : ''}{#if text}<small>{text}</small>{/if}</dd></div>{/each}</dl>{/if}
              <div class="line"><div><h3>Most common values</h3><p class="soft small">People who sent each value, out of the {number(n.people)}. Somebody with several values is in several lines.</p></div><button class="button" onclick={() => sheet(open, n)}>Download as a spreadsheet</button></div>
              <Bars total={n.people} rows={n.values.slice(0, all ? undefined : 10).map(v => ({ name: sayField(v.value, open.unit), note: `${number(v.times)} times`, people: v.people }))} />
              {#if n.values.length > 10}<div><button class="button" onclick={() => (all = !all)}>{all ? 'Show only 10' : `Show ${n.values.length}`}</button></div>{/if}
              {#if all && n.different > n.values.length}<footer>These are the {n.values.length} values with the most people.</footer>{/if}
            {:else}<p class="soft">Nobody sent this in these days. Choose more days, or all devices, at the top.</p>{/if}
          {/snippet}</Load>
        {:else}<p class="soft">Nothing has arrived yet. Give your developer the line below. Numbers appear here by themselves.</p>{/if}</section>
      <section class="card"><header><h2>For your developer</h2><p class="soft small">This line goes into an event. Text, numbers, and true or false work best.</p></header>
        <div class="secret"><code>{example(open)}</code><button class="button" onclick={() => copy(example(open))}>Copy</button></div>
        <footer>Never send names, email addresses or passwords in a field. <a href="/add/?connect={app.id}">All instructions</a></footer></section>
    </div>
  </div>
{/if}
<Confirm bind:this={confirm!} />
<dialog bind:this={dialog} aria-labelledby="field-title"><form method="post" onsubmit={save}>
  <h2 id="field-title">{edited ? `Describe “${edited.key}”` : `New field for ${app.name}`}</h2>
  <div class="field"><label for="field-name">What is it called?</label><input id="field-name" bind:value={name} required maxlength="100" placeholder="For example: Export format" autocomplete="off" aria-describedby="field-help" /><small id="field-help">{#if newKey}Developers send it as <code>{newKey}</code>.{:else}Developers get a short name made from it.{/if}</small></div>
  <div class="field"><label for="field-unit">Unit, if it is a number</label><input id="field-unit" bind:value={unit} maxlength="20" placeholder="For example: pages" autocomplete="off" /></div>
  <div class="field"><label for="field-about">A note for your team</label><input id="field-about" bind:value={about} maxlength="300" placeholder="What does it tell you?" autocomplete="off" /></div>
  <p class="bad" role="alert" hidden={!problem && !taken}>{taken ? 'This app already has a field with this name for developers.' : problem}</p>
  <div class="actions"><button type="button" class="button" onclick={() => dialog?.close()}>Cancel</button><button class="button main" disabled={busy || taken}>{edited ? 'Save' : 'Add field'}</button></div>
</form></dialog>
