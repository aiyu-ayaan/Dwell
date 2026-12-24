<!-- Limits all numbers to the people who ever sent one value of a custom field, and says so. -->
<script lang="ts" module>
  /** A custom field and one of its values. */
  export type Sent = { key: string; value: unknown };
</script>

<script lang="ts">
  import { tick } from 'svelte';
  import { api, message, type App, type Field, type FieldNumbers } from '../lib/api';
  import { nameField, number, sayField } from '../lib/words';
  let { app, sent, choose }: { app: App; sent: Sent | undefined; choose: (sent: Sent | undefined) => void } = $props();
  let dialog = $state<HTMLDialogElement>(), opener = $state<HTMLButtonElement>(), first = $state<HTMLSelectElement>(), fields = $state.raw<Field[]>(), values = $state.raw<FieldNumbers['values']>(), key = $state(''), value = $state(''), problem = $state('');
  let latest = 0;
  const own = $derived(fields?.find(f => f.key === sent?.key));
  const picked = $derived(fields?.find(f => f.key === key));

  // The address holds only the name for developers. The name for people comes from the list.
  $effect(() => { const id = app.id; if (sent) load(id).catch(() => {}); });
  async function load(id: number) { const got = await api<Field[]>('GET', `/apps/${id}/fields`, undefined, { ttl: 60_000 }); if (id === app.id) fields = got.filter(f => f.kind && f.kind !== 'json'); }

  async function open() {
    problem = ''; values = undefined; dialog?.showModal();
    try { await load(app.id); await tick(); first?.focus(); await pick(fields!.some(f => f.key === sent?.key) ? sent!.key : fields![0]?.key ?? ''); } catch (e) { problem = message(e); }
  }
  async function pick(next: string) {
    const mine = ++latest; key = next; value = ''; values = undefined; problem = '';
    if (!next) return;
    try {
      const got = await api<FieldNumbers>('GET', `/reports/field?${new URLSearchParams({ app: String(app.id), days: '90', key: next })}`);
      if (mine !== latest) return;
      values = got.values.filter(v => typeof v.value !== 'object');
      const now = JSON.stringify(sent?.value);
      value = sent?.key === next && values.some(v => JSON.stringify(v.value) === now) ? now : JSON.stringify(values[0]?.value) ?? '';
    } catch (e) { if (mine === latest) problem = message(e); }
  }
  /** The button that was pressed goes away, so the keyboard continues at the one in its place. */
  async function set(next: Sent | undefined) { choose(next); dialog?.close(); await tick(); opener?.focus(); }
  function save(e: SubmitEvent) { e.preventDefault(); if (value) set({ key, value: JSON.parse(value) }); }
</script>

{#if sent}
  <div class="only" role="status">
    <p>Only people who ever sent <strong>{own ? nameField(own) : sent.key}: {sayField(sent.value, own?.unit)}</strong>, with everything they did on all their devices.</p>
    <div class="actions"><button type="button" class="button" bind:this={opener} onclick={open}>Change</button><button type="button" class="button" onclick={() => set(undefined)}>Show everyone</button></div>
  </div>
{:else}
  <button type="button" class="button filter" bind:this={opener} onclick={open}>Filter by a custom field</button>
{/if}

<dialog bind:this={dialog} aria-labelledby="only-title"><form method="post" onsubmit={save}>
  <h2 id="only-title">Show only some people</h2>
  <p class="soft">Every report then counts only people who sent this value at least once, also before the days you chose. It counts everything they did, not only what had this value.</p>
  {#if fields && !fields.length}
    <p>{app.name} has not sent a custom field in the last 90 days. A custom field is something the app sends along, for example the format of an export.</p>
  {:else}
    <div class="field"><label for="only-key">Custom field</label><select id="only-key" bind:this={first} value={key} disabled={!fields} onchange={e => pick(e.currentTarget.value)}>{#each fields ?? [] as f (f.key)}<option value={f.key}>{nameField(f)}</option>{:else}<option value="">Loading</option>{/each}</select></div>
    <div class="field"><label for="only-value">Value</label><select id="only-value" bind:value disabled={!values?.length} aria-describedby="only-help">{#each values ?? [] as v (JSON.stringify(v.value))}<option value={JSON.stringify(v.value)}>{sayField(v.value, picked?.unit)} ({number(v.people)} {v.people === 1 ? 'person' : 'people'})</option>{:else}<option value="">{values ? 'Nothing to choose' : 'Loading'}</option>{/each}</select><small id="only-help">The most common values of the last 90 days</small></div>
  {/if}
  <p class="bad" role="alert" hidden={!problem}>{problem}</p>
  <div class="actions"><button type="button" class="button" onclick={() => dialog?.close()}>Cancel</button><button type="submit" class="button main" disabled={!value}>Show these people</button></div>
</form></dialog>

<style>
  .filter { align-self: start; }
  .only { flex: 1 0 100%; display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: .5rem 1rem; padding: .6rem .6rem .6rem 1rem; border: 1px solid var(--line); border-radius: var(--radius-s); background: var(--raised); }
  .only p { flex: 1 1 16rem; max-width: none; overflow-wrap: anywhere; }
</style>
