<!-- All details that an app sends or will send, in its settings. -->
<script lang="ts">
  import { onMount } from 'svelte';
  import type { App, Field } from '../lib/api';
  import { copy } from '../lib/toast.svelte';
  import { FIELD_KIND, nameField, sayEvent } from '../lib/words';
  import FieldEditor from './FieldEditor.svelte';
  let { list, reload, app }: { list: Field[]; reload: () => Promise<void>; app: App } = $props();
  let editor: FieldEditor, here: HTMLElement;
  // The browser looked for this place before it was loaded.
  onMount(() => { if (location.hash === '#details') here.scrollIntoView(); });
  const mayChange = $derived(app.role !== 'viewer');
</script>

<section class="card" id="details" bind:this={here!}><header class="line"><div><h2>Details <span class="soft small">Custom fields</span></h2><p class="soft small">What the app sends along with things people do. New ones appear by themselves, and their numbers are in Reports.</p></div>{#if mayChange}<button class="button" onclick={() => editor.write()}>Plan a new detail</button>{/if}</header>
  <ul class="rows">{#each list as f (f.key)}<li class="line"><div><strong>{nameField(f)}</strong> <span class="soft small">{f.kind ? FIELD_KIND[f.kind] : 'Nothing has arrived'}{f.unit ? `, in ${f.unit}` : ''}</span><code class="dev">{f.key}</code>
      {#if f.about}<p class="soft small">{f.about}</p>{/if}{#if f.events.length}<p class="soft small">Sent with {#each f.events as e, i (e)}{i ? ', ' : ''}<a href="/reports/event/?{new URLSearchParams({ name: e, app: String(app.id) })}">{sayEvent(e)}</a>{/each}</p>{/if}</div>
    <div class="actions">{#if !f.kind}<button class="button" onclick={() => copy(`"props": { ${JSON.stringify(f.key)}: "..." }`)}>Copy for the developer</button>{/if}{#if mayChange}<button class="button" onclick={() => editor.write(f)}>{f.described ? 'Edit' : 'Rename'}</button>{#if f.described}<button class="button danger" onclick={() => editor.forget(f)}>Remove description</button>{/if}{/if}</div></li>{:else}<li class="soft">None yet.</li>{/each}</ul></section>
<FieldEditor bind:this={editor!} {list} {reload} {app} />
