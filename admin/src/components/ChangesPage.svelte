<script lang="ts">
  import { api, message, type Member } from '../lib/api';
  import { sayChange, when } from '../lib/words';
  import type { Context } from './Shell.svelte';
  let { every: apps, owner }: Context = $props();
  type Entry = { id: number; at: string; member: number | null; app: number | null; action: string; details: Record<string, unknown> };
  const appNames = $derived(new Map(apps.map(a => [a.id, a.name])));
  const load = async () => {
    const [entries, { members }] = await Promise.all([api<Entry[]>('GET', '/audit'), api<{ members: Member[] }>('GET', '/team')]);
    return { entries, memberNames: new Map(members.map(m => [m.id, m.name])) };
  };
</script>

{#if !owner}<p class="soft">Only owners can see this.</p>{:else}
  {#await load()}
    <section class="card"><div class="skeleton-inline" role="status" aria-label="Loading"><span class="sr">Loading</span><span class="skel-bar skel-w-lg" aria-hidden="true"></span><span class="skel-bar skel-w-full" aria-hidden="true"></span><span class="skel-bar skel-w-md" aria-hidden="true"></span></div></section>
  {:then { entries, memberNames }}
    <section class="card"><div class="scroll"><table><thead><tr><th scope="col">When</th><th scope="col">Who</th><th scope="col">What</th><th scope="col">App</th></tr></thead>
      <tbody>{#each entries as e (e.id)}<tr><td><time datetime={e.at}>{when(e.at)}</time></td><td>{e.member !== null ? (memberNames.get(e.member) ?? 'Somebody who left') : e.details.by === 'server' ? 'Your server' : 'Somebody who left'}</td><td>{sayChange(e.action)}{#if typeof e.details.key === 'string'}{' '}<code>{e.details.key}</code>{:else if typeof e.details.member === 'number'}: {memberNames.get(e.details.member) ?? 'somebody who left'}{/if}</td><td>{e.app !== null ? (appNames.get(e.app) ?? '') : ''}</td></tr>{:else}<tr><td colspan="4" class="soft">Nothing was changed yet.</td></tr>{/each}</tbody></table></div></section>
  {:catch e}<p class="bad" role="alert">{message(e)}</p>{/await}
{/if}
