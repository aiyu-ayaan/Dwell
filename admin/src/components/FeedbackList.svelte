<script lang="ts">
  import { api, message, type App, type Feedback } from '../lib/api';
  import { country, deviceWords, number, PLATFORM, when } from '../lib/words';
  import { note } from '../lib/toast.svelte';
  import Confirm from './Confirm.svelte';
  import AppTag from './AppTag.svelte';
  import Icon from './Icon.svelte';
  import Ratings from './Ratings.svelte';
  import Stars from './Stars.svelte';
  let { apps, app, dev, reload }: { apps: App[]; app: App | undefined; dev: boolean; reload: () => Promise<void> } = $props();
  const KINDS = { problem: 'Problem', idea: 'Idea', rating: 'Rating', other: 'Other' };
  let done = $state(false), kind = $state(''), list = $state<Feedback[]>(), error = $state(''), busyId = $state(''), removed = $state(0), latest = 0, confirm: Confirm;
  const shown = $derived(list?.filter(f => !kind || f.kind === kind) ?? []);
  const mayChange = (id: number) => apps.find(a => a.id === id)?.role !== 'viewer';
  const path = (f: Feedback) => `/apps/${f.app}/feedback/${f.id}`;

  async function load(isDone: boolean) {
    const mine = ++latest; // a slow answer for an earlier choice is not shown
    try { const got = await api<Feedback[]>('GET', `/feedback?done=${isDone}${app ? `&app=${app.id}` : dev ? '&dev=true' : ''}`); if (mine === latest) { list = got; error = ''; } } catch (e) { if (mine === latest) error = message(e); }
  }
  $effect(() => {
    const isDone = done;
    load(isDone);
    const timer = setInterval(() => { if (!document.hidden) load(isDone); }, 30_000);
    return () => { latest++; clearInterval(timer); };
  });
  async function mark(f: Feedback) {
    const key = `${f.app}:${f.id}`;
    busyId = key;
    try { await api('PUT', path(f), { done: !done }); note(done ? 'Moved back to new' : 'Marked as done'); await Promise.all([load(done), reload()]); } catch (e) { error = message(e); }
    busyId = '';
  }
  const remove = (f: Feedback) => confirm.show({ title: 'Delete this feedback?', text: 'It is gone for everybody in the team and cannot be brought back.', yes: 'Delete', act: async () => { await api('DELETE', path(f)); removed++; await Promise.all([load(done), reload()]); } });
</script>

{#key removed}<Ratings {apps} {app} {dev} />{/key}
<div class="tools">
  <div class="pick" role="group" aria-label="Show"><button type="button" aria-pressed={!done} onclick={() => (done = false)}>New</button><button type="button" aria-pressed={done} onclick={() => (done = true)}>Done</button></div>
  <select bind:value={kind} aria-label="Kind"><option value="">Every kind</option>{#each Object.entries(KINDS) as [id, name] (id)}<option value={id}>{name}</option>{/each}</select>
  {#if list && kind}<span class="soft small" role="status" aria-live="polite">Showing {number(shown.length)} of {number(list.length)}</span>{/if}
</div>
{#if error}<div class="notice bad" role="alert"><p>{error}</p><button type="button" class="button" onclick={() => load(done)}>Try again</button></div>{/if}
{#if !list && !error}
  <div class="skeleton" role="status"><span class="sr">Loading feedback</span><div class="skel-card"><span class="skel-bar skel-w-md"></span><span class="skel-bar skel-w-full"></span><span class="skel-bar skel-w-lg"></span></div><div class="skel-card"><span class="skel-bar skel-w-sm"></span><span class="skel-bar skel-w-full"></span><span class="skel-bar skel-w-md"></span></div></div>
{:else if list && !shown.length}
  <section class="blank"><h2>{done ? 'Nothing is marked as done' : 'Nothing new'}</h2><p class="soft">{done || kind ? 'Change the choices above to see more.' : 'Apps send feedback with the same key as their numbers. A developer finds the format in contract/README.md.'}</p></section>
{:else if shown.length}
  <ul class="card rows letters">{#each shown as f (f.app + f.id)}
    <li>
      <div>
      {#if f.message}<p class="letter">{f.message}</p>{/if}
      <div class="meta"><span class="chip">{KINDS[f.kind]}</span>{#if f.score}<span class="with"><Stars value={f.score} /><span class="sr">{f.score} of 5</span></span>{/if}{#if !app}<AppTag app={apps.find(a => a.id === f.app)} />{/if}<span class="with"><Icon name={f.platform} />{PLATFORM[f.platform]} {f.version}</span>{#each deviceWords(f) as part, i (i)}<span>{part}</span>{/each}{#if f.country}<span>{country(f.country)}</span>{/if}<time datetime={f.at}>{when(f.at)}</time></div>
      </div>
      {#if mayChange(f.app)}<div class="actions"><button type="button" class="button quiet" disabled={busyId === `${f.app}:${f.id}`} aria-busy={busyId === `${f.app}:${f.id}`} onclick={() => mark(f)}>{#if !done}<Icon name="check" />{/if}{done ? 'Move back to new' : 'Mark as done'}</button><button type="button" class="button quiet danger" disabled={busyId === `${f.app}:${f.id}`} onclick={() => remove(f)}>Delete</button></div>{/if}
    </li>{/each}</ul>
  {#if list!.length === 200}<p class="soft">These are the newest 200.</p>{/if}
{/if}
<Confirm bind:this={confirm!} />
