<script lang="ts">
  import { api, message, type App, type Feedback } from '../lib/api';
  import { country, PLATFORM, when } from '../lib/words';
  import { note } from '../lib/toast.svelte';
  import Confirm from './Confirm.svelte';
  import Icon from './Icon.svelte';
  let { apps, app, reload }: { apps: App[]; app: App | undefined; reload: () => Promise<void> } = $props();
  const KINDS = { problem: 'Problem', idea: 'Idea', rating: 'Rating', other: 'Other' };
  let done = $state(false), kind = $state(''), list = $state<Feedback[]>(), error = $state(''), confirm: Confirm;
  const shown = $derived(list?.filter(f => !kind || f.kind === kind) ?? []);
  const nameOf = (id: number) => apps.find(a => a.id === id)?.name ?? '';
  const mayChange = (id: number) => apps.find(a => a.id === id)?.role !== 'viewer';
  const path = (f: Feedback) => `/apps/${f.app}/feedback/${f.id}`;

  async function load(done: boolean) {
    try { list = await api<Feedback[]>('GET', `/feedback?done=${done}${app ? `&app=${app.id}` : ''}`); error = ''; } catch (e) { error = message(e); }
  }
  $effect(() => { load(done); });
  async function mark(f: Feedback) {
    try { await api('PUT', path(f), { done: !done }); note(done ? 'Moved back to new' : 'Marked as done'); await Promise.all([load(done), reload()]); } catch (e) { error = message(e); }
  }
  const remove = (f: Feedback) => confirm.show({ title: 'Delete this feedback?', text: 'It is gone for everybody in the team and cannot be brought back.', yes: 'Delete', act: async () => { await api('DELETE', path(f)); await Promise.all([load(done), reload()]); } });
</script>

<div class="tools">
  <div class="pick" role="group" aria-label="Show"><button aria-pressed={!done} onclick={() => (done = false)}>New</button><button aria-pressed={done} onclick={() => (done = true)}>Done</button></div>
  <select bind:value={kind} aria-label="Kind"><option value="">Every kind</option>{#each Object.entries(KINDS) as [id, name] (id)}<option value={id}>{name}</option>{/each}</select>
</div>
{#if error}<p class="bad" role="alert">{error}</p>{/if}
{#if list && !shown.length}
  <section class="blank"><h2>{done ? 'Nothing is marked as done' : 'Nothing new'}</h2><p class="soft">{done || kind ? 'Change the choices above to see more.' : 'Apps send feedback with the same key as their numbers. A developer finds the format in contract/README.md.'}</p></section>
{:else if shown.length}
  <ul class="letters">{#each shown as f (f.app + f.id)}
    <li class="card">
      <div class="meta"><span class="chip">{KINDS[f.kind]}</span>{#if f.score}<strong>{f.score} of 5</strong>{/if}{#if !app}<span>{nameOf(f.app)}</span>{/if}<span class="with"><Icon name={f.platform} />{PLATFORM[f.platform]} {f.version}</span>{#if f.country}<span>{country(f.country)}</span>{/if}<time datetime={f.at}>{when(f.at)}</time></div>
      {#if f.message}<p class="letter">{f.message}</p>{/if}
      {#if mayChange(f.app)}<div class="actions"><button class="button" onclick={() => mark(f)}>{done ? 'Move back to new' : 'Mark as done'}</button><button class="button danger" onclick={() => remove(f)}>Delete</button></div>{/if}
    </li>{/each}</ul>
  {#if list!.length === 200}<p class="soft">These are the newest 200.</p>{/if}
{/if}
<Confirm bind:this={confirm!} />
