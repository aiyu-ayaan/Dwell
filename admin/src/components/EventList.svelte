<!-- The names an app may send, one list for all devices. Dwell takes in every name, and only says which ones are not on the list. -->
<script lang="ts">
  import { tick } from 'svelte';
  import { api, message, type App, type EventName, type EventNames } from '../lib/api';
  import { note } from '../lib/toast.svelte';
  import { dayName, FIELD_KIND, PLATFORM, sayEvent } from '../lib/words';
  import Confirm from './Confirm.svelte';
  import Icon from './Icon.svelte';
  import Icons from './Icons.svelte';
  let { app, list, changed }: { app: App; list: EventNames; changed: () => Promise<unknown> } = $props();
  const FEW = 10, path = $derived(`/apps/${app.id}/events`), mayChange = $derived(app.role !== 'viewer');
  let dialog = $state<HTMLDialogElement>(), heading = $state<HTMLElement>(), confirm: Confirm, edited = $state.raw<EventName>(), title = $state(''), about = $state(''), problem = $state(''), busy = $state(false), all = $state(false);
  const missing = $derived(list.events.filter(e => e.missing)), calm = $derived(list.events.filter(e => !e.missing)), arrived = $derived(list.events.filter(e => e.last));
  const kinds = (of: EventNames['differ'][number]['sent'][number]) => `${PLATFORM[of.platform]} sends ${of.kinds.map(k => FIELD_KIND[k].toLowerCase()).join(' and ')}`;

  /** A row that is done goes away with its button. The keyboard then continues at the heading. */
  async function settle() { await tick(); if (document.activeElement === document.body) heading?.focus(); }
  async function add(names: string[], text: string) {
    busy = true; problem = '';
    try { await api('POST', path, { names }); await changed(); note(text); } catch (e) { problem = message(e); }
    busy = false; settle();
  }
  function write(e: EventName) { edited = e; title = e.title; about = e.about; problem = ''; dialog?.showModal(); }
  async function save(e: SubmitEvent) {
    e.preventDefault(); if (!edited) return;
    busy = true; problem = '';
    try { await api('PUT', `${path}/${encodeURIComponent(edited.name)}`, { title, about }); dialog?.close(); await changed(); note('Saved'); } catch (e) { problem = message(e); }
    busy = false; settle();
  }
  const forget = (e: EventName) => { dialog?.close(); confirm.show({ title: `Take “${sayEvent(e.name, app)}” off the list?`, yes: 'Take off the list', undo: true, text: `The numbers stay, but its name and description are removed.${list.started ? ' If it arrives again, Dwell tells you.' : ''}`, act: async () => { await api('DELETE', `${path}/${encodeURIComponent(e.name)}`); await changed(); note('Taken off the list'); } }); };
  const stop = () => confirm.show({ title: 'Stop comparing with the list?', yes: 'Stop comparing', undo: true, text: 'Dwell no longer tells you about new names and different types. The list stays, and you can start again.', act: async () => { await api('DELETE', path); await changed(); note('Stopped'); } });
</script>

{#snippet row(e: EventName)}
  <li class="line">
    <div><strong>{sayEvent(e.name, app)}</strong><code class="dev">{e.name}</code>{#if e.about}<p class="soft small">{e.about}</p>{/if}
      <div class="meta">{#if e.last}<Icons on={e.platforms} /><span>Last on {dayName(e.last)}</span>{:else}<span>Nothing has arrived yet</span>{/if}{#if list.started && !e.listed && !e.missing}<span>Not on the list</span>{/if}</div></div>
    {#if mayChange}<div class="actions">{#if e.missing}<button type="button" class="button" disabled={busy} onclick={() => add([e.name], 'Added to the list')}>Add to the list</button>{/if}<button type="button" class="link" onclick={() => write(e)}>Edit<span class="sr"> {sayEvent(e.name, app)}</span></button></div>{/if}
  </li>
{/snippet}

<Confirm bind:this={confirm!} />
<section class="card" aria-labelledby="names-title">
  <header><h2 id="names-title" tabindex="-1" bind:this={heading}>The list of names</h2><p class="soft small">One list for web, desktop and Android. A name that is not on it is still counted, and Dwell tells you.</p></header>
  {#if !list.started}
    <div class="stack tight">
      <p>Dwell does not compare yet. {arrived.length ? `Start with the ${arrived.length === 1 ? 'one name that has' : `${arrived.length} names that have`} arrived so far. After that you hear about new names, for example when somebody makes a typing mistake.` : 'Nothing has arrived so far, so you hear about every name from the start.'}</p>
      {#if mayChange}<div><button type="button" class="button main" disabled={busy} onclick={() => add(arrived.map(e => e.name), 'The list is started')}>{arrived.length ? 'Start the list with these' : 'Start the list'}</button></div>{/if}
    </div>
  {:else if !missing.length && !list.differ.length}
    <p class="with"><Icon name="check" />Every name of the last 7 days is on the list, and all devices send the same types.</p>
  {/if}
  {#if missing.length}
    <div class="line"><h3 class="with"><Icon name="warn" />Not on the list</h3>{#if mayChange && missing.length > 1}<button type="button" class="link" disabled={busy} onclick={() => add(missing.map(e => e.name), 'Added to the list')}>Add all {missing.length}</button>{/if}</div>
    <p class="soft small">These arrived in the last 7 days. A name that is a mistake has to be corrected in the app.</p>
    <ul class="rows">{#each missing as e (e.name)}{@render row(e)}{/each}</ul>
  {/if}
  {#if list.differ.length}
    <h3 class="with"><Icon name="warn" />Different types</h3>
    <p class="soft small">The same custom field came as different types in the last 7 days, so its values cannot be compared well. A developer has to choose one.</p>
    <ul class="rows">{#each list.differ as d (`${d.event} ${d.key}`)}<li><strong>{sayEvent(d.key)}</strong> in “{sayEvent(d.event, app)}”<code class="dev">{d.event}, {d.key}</code><span class="soft">{d.sent.map(kinds).join('. ')}.</span></li>{/each}</ul>
  {/if}
  <p class="bad" role="alert" hidden={!problem || dialog?.open}>{problem}</p>
  {#if calm.length}
    <details class="more"><summary>{list.started ? 'All names' : 'The names so far'} ({calm.length})</summary>
      <ul class="rows">{#each all ? calm : calm.slice(0, FEW) as e (e.name)}{@render row(e)}{/each}</ul>
      {#if calm.length > FEW}<div><button type="button" class="button" aria-expanded={all} onclick={() => (all = !all)}>{all ? `Show only ${FEW}` : `Show all ${calm.length}`}</button></div>{/if}
    </details>
  {/if}
  {#if list.started && mayChange}<footer><button type="button" class="link" onclick={stop}>Stop comparing with the list</button></footer>{/if}
</section>

<dialog bind:this={dialog} aria-labelledby="event-title">{#if edited}<form method="post" onsubmit={save}>
  <h2 id="event-title">Describe “{edited.name}”</h2>
  <div class="field"><label for="event-name">What do people do?</label><input id="event-name" bind:value={title} maxlength="100" placeholder={sayEvent(edited.name)} autocomplete="off" aria-describedby="event-help" /><small id="event-help">Shown on every page. Leave it empty to use “{sayEvent(edited.name)}”.</small></div>
  <div class="field"><label for="event-about">A note for your team</label><input id="event-about" bind:value={about} maxlength="300" placeholder="When exactly is it sent?" autocomplete="off" /></div>
  <p class="bad" role="alert" hidden={!problem}>{problem}</p>
  <div class="actions">{#if edited.listed}<button type="button" class="button quiet danger" disabled={busy} onclick={() => forget(edited!)}>Take off the list</button>{/if}<button type="button" class="button" onclick={() => dialog?.close()}>Cancel</button><button type="submit" class="button main" disabled={busy}>Save</button></div>
</form>{/if}</dialog>
