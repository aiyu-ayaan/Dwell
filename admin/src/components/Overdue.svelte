<!-- Deletions that should be finished by now. Shows nothing while all is well. -->
<script lang="ts">
  import { onMount } from 'svelte';
  import { api, message } from '../lib/api';
  import { number, when } from '../lib/words';
  import Icon from './Icon.svelte';
  type Late = { app: number; name: string | null; count: number; since: string };
  let late = $state.raw<Late[]>([]), error = $state('');
  onMount(async () => { try { late = await api<Late[]>('GET', '/overdue-deletions'); } catch (e) { error = message(e); } });
</script>

{#if error}<p class="bad" role="alert">It is not known whether all deletions are finished. {error}</p>{/if}
{#if late.length}<div class="notice bad" role="alert"><Icon name="warn" /><p><strong>Some deletions are not finished.</strong>
  {#each late as l (l.app)}{l.name ?? `An app that was deleted (number ${l.app})`}: {number(l.count)} open, the oldest from {when(l.since)}. {/each}
  Dwell tries again each night. If this stays, look at the log of the service “writer”, and whether the disk of ClickHouse is full.</p></div>{/if}
