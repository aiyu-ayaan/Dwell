<!-- Custom fields: a list, and the values of the one that is open. New ones appear by themselves. -->
<script lang="ts">
  import type { App, Field } from '../lib/api';
  import { READY } from '../lib/ready';
  import { copy } from '../lib/toast.svelte';
  import { FIELD_KIND, nameField, sayEvent } from '../lib/words';
  import Blank from './Blank.svelte';
  import FieldEditor from './FieldEditor.svelte';
  import FieldValues from './FieldValues.svelte';
  import Icon from './Icon.svelte';
  let { list, reload, app, query, to, first }: { list: Field[]; reload: () => Promise<void>; app: App; query: string; /** The field that is open at the start. */ first?: string; to: (path: string, app?: number) => string } = $props();
  // svelte-ignore state_referenced_locally -- only the start, then the person chooses
  let picked = $state(first), editor: FieldEditor, detail = $state<HTMLElement>();
  const example = (f: Field) => `"props": { ${JSON.stringify(f.key)}: ${JSON.stringify(READY.find(r => r.key === f.key)?.example ?? '...')} }`;
  const mayChange = $derived(app.role !== 'viewer'), open = $derived(list.find(f => f.key === picked) ?? list[0]);
  // On a phone the values are below the list.
  function pick(key: string) { picked = key; requestAnimationFrame(() => { if (detail && detail.getBoundingClientRect().top > innerHeight * .6) detail.scrollIntoView(); }); }
</script>

{#snippet add()}{#if mayChange}<button type="button" class="button main" onclick={() => editor.write()}><Icon name="plus" />Add custom field</button>{/if}{/snippet}

{#if !list.length}<Blank icon="reports" title="No custom fields yet" text="A custom field is something {app.name} sends along with what people do, for example the format of an export. Add one here, or let a developer send it. It then appears by itself.">{@render add()}</Blank>
{:else}
  <div class="split"><section class="card" aria-label="Custom fields"><header class="line"><h2>Custom fields</h2><span class="soft small">{list.length}</span></header>
      <ul class="keys">{#each list as f (f.key)}<li><button type="button" aria-current={f === open ? 'true' : undefined} onclick={() => pick(f.key)}><strong>{nameField(f)}</strong><small>{f.kind ? FIELD_KIND[f.kind] : 'Nothing has arrived'}</small></button></li>{/each}</ul>{@render add()}</section>
    <div class="stack" id="field" bind:this={detail}>{#key open.key}
      {#if open.kind}<FieldValues field={open} {query} edit={mayChange ? () => editor.write(open) : undefined} />
      {:else}<section class="card"><header><h2>{nameField(open)}</h2><code class="dev">{open.key}</code><p class="soft small">Nothing has arrived. Your developer sends it along with an event:</p></header><pre>{example(open)}</pre>
        <div class="actions"><button type="button" class="button" onclick={() => copy(example(open))}>Copy for the developer</button>{#if mayChange}<button type="button" class="button" onclick={() => editor.write(open)}>Edit</button>{/if}</div></section>{/if}
      {#if open.events.length}<section class="card"><header><h2>Sent when people do this</h2></header><div class="actions">{#each open.events as e (e)}<a class="button" href={to(`/reports/event/?${new URLSearchParams({ name: e, by: open.key })}`, app.id)}>{sayEvent(e, app)}<Icon name="next" /></a>{/each}</div></section>{/if}
      {#if mayChange && open.described}<div><button type="button" class="button danger" onclick={() => editor.forget(open)}>Remove its name and description</button></div>{/if}{/key}</div></div>
{/if}
<FieldEditor bind:this={editor!} {list} reload={async (_, key) => { await reload(); if (key) pick(key); }} {app} />
