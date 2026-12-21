<script lang="ts">
  import { api, message, type Member } from '../lib/api';
  import { sayChange, when } from '../lib/words';
  import type { Context } from './Shell.svelte';
  let { apps, owner }: Context = $props();
  type Entry = { id: number; at: string; member: number | null; app: number | null; action: string; details: Record<string, unknown> };
  const load = () => Promise.all([api<Entry[]>('GET', '/audit'), api<{ members: Member[] }>('GET', '/team')]);
</script>

{#if !owner}<p class="soft">Only owners can see this.</p>{:else}
  {#await load()}<p class="soft" role="status">Loading</p>{:then [entries, { members }]}
    <section class="card"><div class="scroll"><table><thead><tr><th>When</th><th>Who</th><th>What</th><th>App</th></tr></thead>
      <tbody>{#each entries as e (e.id)}<tr><td><time datetime={e.at}>{when(e.at)}</time></td><td>{members.find(m => m.id === e.member)?.name ?? 'Somebody who left'}</td><td>{sayChange(e.action)}{#if typeof e.details.key === 'string'}{' '}<code>{e.details.key}</code>{:else if typeof e.details.member === 'number'}: {members.find(m => m.id === e.details.member)?.name ?? 'somebody who left'}{/if}</td><td>{apps.find(a => a.id === e.app)?.name ?? ''}</td></tr>{:else}<tr><td colspan="4" class="soft">Nothing was changed yet.</td></tr>{/each}</tbody></table></div></section>
  {:catch e}<p class="bad" role="alert">{message(e)}</p>{/await}
{/if}
