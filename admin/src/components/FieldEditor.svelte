<!-- Names a detail that apps send ("custom field"), or removes that name again. -->
<script lang="ts">
  import { api, message, type App, type Field } from '../lib/api';
  import { note } from '../lib/toast.svelte';
  import { keyFor, nameField, sayEvent } from '../lib/words';
  import Confirm from './Confirm.svelte';
  let { list, reload, app }: { list: Field[]; reload: () => Promise<void>; app: App } = $props();
  let dialog = $state<HTMLDialogElement>(), edited = $state.raw<Field>(), name = $state(''), about = $state(''), unit = $state(''), problem = $state(''), busy = $state(false), confirm: Confirm;
  const newKey = $derived(edited?.key ?? keyFor(name)), taken = $derived(!edited && list.some(f => f.key === newKey));
  export function write(f?: Field) { edited = f; name = f ? nameField(f) : ''; about = f?.about ?? ''; unit = f?.unit ?? ''; problem = ''; dialog?.showModal(); }
  export const forget = (f: Field) => confirm.show({ title: `Remove the description of “${nameField(f)}”?`, yes: 'Remove description', text: f.people ? `The numbers stay. It is then called ${sayEvent(f.key)} again.` : 'Nothing has arrived for it, so it leaves the list.', act: async () => { await api('DELETE', `/apps/${app.id}/fields/${encodeURIComponent(f.key)}`); await reload(); note('Description removed'); } });
  async function save(e: SubmitEvent) {
    e.preventDefault();
    if (!newKey) { problem = 'Use some letters from a to z in the name, so developers can write it.'; return; }
    busy = true; problem = '';
    try { await api('PUT', `/apps/${app.id}/fields/${encodeURIComponent(newKey)}`, { name, about, unit }); await reload(); dialog?.close(); note('Saved'); } catch (e) { problem = message(e); }
    busy = false;
  }
</script>

<Confirm bind:this={confirm!} />
<dialog bind:this={dialog} aria-labelledby="field-title"><form method="post" onsubmit={save}>
  <h2 id="field-title">{edited ? `Describe “${edited.key}”` : `New detail for ${app.name}`}</h2>
  <div class="field"><label for="field-name">What is it called?</label><input id="field-name" bind:value={name} required maxlength="100" placeholder="For example: Export format" autocomplete="off" aria-describedby="field-help" /><small id="field-help">{#if newKey}Developers send it as <code>{newKey}</code>.{:else}Developers get a short name made from it.{/if}</small></div>
  <div class="field"><label for="field-unit">Unit, if it is a number</label><input id="field-unit" bind:value={unit} maxlength="20" placeholder="For example: pages" autocomplete="off" /></div>
  <div class="field"><label for="field-about">A note for your team</label><input id="field-about" bind:value={about} maxlength="300" placeholder="What does it tell you?" autocomplete="off" /></div>
  <p class="bad" role="alert" hidden={!problem && !taken}>{taken ? 'This app already has a detail with this name for developers.' : problem}</p>
  <div class="actions"><button type="button" class="button" onclick={() => dialog?.close()}>Cancel</button><button class="button main" disabled={busy || taken}>{edited ? 'Save' : 'Add detail'}</button></div>
</form></dialog>
