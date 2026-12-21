<script lang="ts">
  import type { Field } from '../lib/api';
  import Shell from './Shell.svelte';
  import AppTag from './AppTag.svelte';
  import FieldsPage from './FieldsPage.svelte';
  import Load from './Load.svelte';
</script>

<Shell page="fields" title="Custom fields" lead="Details that your app sends along with what people do, for example the format of an export. Developers call them event properties." filters>
  {#snippet children(context)}
    {#if context.app}{@const app = context.app}{#key app.id}<Load path="/apps/{app.id}/fields">{#snippet children(list: Field[], load)}<FieldsPage {list} reload={load} {app} days={context.days} platform={context.platform} />{/snippet}</Load>{/key}
    {:else}<section class="card"><header><h2>Which app?</h2><p class="soft small">Each app has its own fields.</p></header>
      <div class="choose">{#each context.apps as a (a.id)}<a href={context.to('/fields/', a.id)}><AppTag app={a} /></a>{:else}<p class="soft">There is no app yet.</p>{/each}</div></section>{/if}
  {/snippet}
</Shell>
