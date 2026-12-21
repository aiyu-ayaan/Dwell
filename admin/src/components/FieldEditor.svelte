<!-- Adds custom fields, ready-made or own, or names one, or removes that name again. Without `app` it asks for the app first. -->
<script lang="ts">
  import { api, message, type App, type Field } from '../lib/api';
  import { READY } from '../lib/ready';
  import { note } from '../lib/toast.svelte';
  import { keyFor, nameField, sayEvent } from '../lib/words';
  import Confirm from './Confirm.svelte';
  let { app, apps = [], list, reload }: { app?: App; /** To choose from when no app is given. */ apps?: App[]; list?: Field[]; /** After a change, with the app and the field that was saved first. */ reload: (app: App, key?: string) => Promise<void> | void } = $props();
  let dialog = $state<HTMLDialogElement>(), edited = $state.raw<Field>(), own = $state(false), picked = $state<string[]>([]), name = $state(''), about = $state(''), unit = $state(''), problem = $state(''), busy = $state(false), confirm: Confirm;
  let chosen = $state<number>(), loaded = $state.raw<Field[]>();
  const into = $derived(app ?? apps.find(a => a.id === chosen)), known = $derived(app ? list : loaded);
  const newKey = $derived(edited?.key ?? keyFor(name)), has = (key: string) => !!known?.some(f => f.key === key), taken = $derived(!edited && own && has(newKey));
  export function write(f?: Field) { edited = f; own = !!f; picked = []; name = f ? nameField(f) : ''; about = f?.about ?? ''; unit = f?.unit ?? ''; problem = ''; dialog?.showModal(); if (!app && apps.length) choose(chosen ?? apps[0].id); }
  /** What this app already has, so nothing is written over. */
  async function choose(id: number) {
    chosen = id; loaded = undefined; picked = []; problem = '';
    try { const got = await api<Field[]>('GET', `/apps/${id}/fields`); if (chosen === id) loaded = got; } catch (e) { if (chosen === id) problem = message(e); }
  }
  export const forget = (f: Field) => confirm.show({ title: `Remove the description of “${nameField(f)}”?`, yes: 'Remove description', text: f.people ? `The numbers stay. It is then called ${sayEvent(f.key)} again.` : 'Nothing has arrived for it, so it leaves the list.', act: async () => { await api('DELETE', `/apps/${app!.id}/fields/${encodeURIComponent(f.key)}`); await reload(app!); note('Description removed'); } });
  async function save(e: SubmitEvent) {
    e.preventDefault(); if (!into || !known) return;
    if (own && !newKey) { problem = 'Use some letters from a to z in the name, so developers can write it.'; return; }
    const all = own ? [{ key: newKey, name, about, unit }] : READY.filter(r => picked.includes(r.key));
    if (!all.length) { problem = 'Tick at least one field, or make your own.'; return; }
    busy = true; problem = '';
    try {
      for (const f of all) { await api('PUT', `/apps/${into.id}/fields/${encodeURIComponent(f.key)}`, { name: f.name, about: f.about, unit: f.unit }); picked = picked.filter(k => k !== f.key); }
      dialog?.close(); note(edited ? 'Saved' : all.length === 1 ? 'Custom field added' : `${all.length} custom fields added`); await reload(into, all[0].key);
    } catch (e) { problem = message(e); }
    busy = false;
  }
</script>

<Confirm bind:this={confirm!} />
<dialog class="wide" bind:this={dialog} aria-labelledby="field-title"><form method="post" onsubmit={save}>
  <h2 id="field-title">{edited ? `Describe “${edited.key}”` : `Add custom fields${app ? ` to ${app.name}` : ''}`}</h2>
  {#if !app}<div class="field"><label for="field-app">For which app?</label><select id="field-app" value={chosen} onchange={e => choose(Number(e.currentTarget.value))}>{#each apps as a (a.id)}<option value={a.id}>{a.name}</option>{/each}</select></div>{/if}
  {#if !edited}<div class="pick" role="group" aria-label="Kind of field"><button type="button" aria-pressed={!own} onclick={() => { own = false; problem = ''; }}>Ready-made</button><button type="button" aria-pressed={own} onclick={() => { own = true; problem = ''; }}>My own</button></div>{/if}
  {#if own}
    <div class="field"><label for="field-name">What is it called?</label><input id="field-name" bind:value={name} required maxlength="100" placeholder="For example: Export format" autocomplete="off" aria-invalid={taken || (!!name.trim() && !newKey) ? 'true' : undefined} aria-describedby={taken || problem ? 'field-help field-error' : 'field-help'} /><small id="field-help">{#if newKey}Developers send it as <code>{newKey}</code>.{:else}Developers get a short name made from it.{/if}</small></div>
    <div class="field"><label for="field-unit">Unit, if it is a number</label><input id="field-unit" bind:value={unit} maxlength="20" placeholder="For example: pages" autocomplete="off" /></div>
    <div class="field"><label for="field-about">A note for your team</label><input id="field-about" bind:value={about} maxlength="300" placeholder="What does it tell you?" autocomplete="off" /></div>
  {:else}
    <fieldset class="ready"><legend class="sr">Ready-made fields</legend>{#each READY as r (r.key)}<label class={['choice', has(r.key) && 'there']}><input type="checkbox" value={r.key} bind:group={picked} disabled={!known || has(r.key)} /><span><strong>{r.name}</strong><small>{has(r.key) ? 'Already there' : r.about}</small></span></label>{/each}</fieldset>
  {/if}
  {#if !edited}<p class="soft small">Your app has to send a field before numbers appear. Dwell shows what your developer has to write.</p>{/if}
  <p id="field-error" class="bad" role="alert" hidden={!problem && !taken}>{taken ? 'This app already has a custom field with this name for developers.' : problem}</p>
  <div class="actions"><button type="button" class="button" onclick={() => dialog?.close()}>Cancel</button><button type="submit" class="button main" disabled={busy || taken || !known || (!own && !picked.length)}>{edited ? 'Save' : !own && picked.length > 1 ? `Add ${picked.length} fields` : 'Add field'}</button></div>
</form></dialog>
