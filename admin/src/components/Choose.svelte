<!-- For pages that only make sense for one app. -->
<script lang="ts">
  import type { App } from '../lib/api';
  let { apps, text }: { apps: App[]; text: string } = $props();
</script>

<section class="card"><header><h2>Choose an app</h2><p class="soft">{text}</p></header>
  {#if apps.length}<ul class="choose">{#each apps as a (a.id)}<li><a href="?app={a.id}"><span class="mark" aria-hidden="true">{a.name[0]}</span>{a.name}</a></li>{/each}</ul>{:else}<p class="soft">There is no app here yet.</p>{/if}
</section>
