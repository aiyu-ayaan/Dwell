<script lang="ts">
  import type { Access, App, Role } from '../lib/api';
  import { ROLE } from '../lib/words';
  let { value = $bindable(), apps, id }: { value: Access; apps: App[]; id: string } = $props();
  const set = (app: number, role: string) => { const { [app]: _, ...rest } = value.apps; value.apps = role ? { ...rest, [app]: role as Role } : rest; };
</script>

<div class="field"><label for="{id}-role">All apps, also later ones</label>
  <select id="{id}-role" bind:value={() => value.role ?? '', v => (value.role = (v || null) as Role | null)}><option value="">Only the apps chosen below</option><option value="viewer">Can look</option><option value="editor">Can change controls, keys and feedback</option><option value="owner">Owner: everything, also the team</option></select></div>
{#if apps.length && value.role !== 'owner' && value.role !== 'editor'}
  <fieldset class="field"><legend>{value.role ? 'More for single apps' : 'Single apps'}</legend>
    {#each apps as a (a.id)}<label class="line"><span>{a.name}</span><select value={value.apps[a.id] ?? ''} onchange={e => set(a.id, e.currentTarget.value)}><option value="">{value.role ? 'The same as above' : 'No access'}</option>{#if !value.role}<option value="viewer">{ROLE.viewer}</option>{/if}<option value="editor">{ROLE.editor}</option></select></label>{/each}</fieldset>
{/if}
