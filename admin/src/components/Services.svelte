<!-- The company's own login services, for example Google. Without any, nothing is shown. -->
<script lang="ts">
  import { onMount } from 'svelte';
  import { api, message, type Provider } from '../lib/api';
  let { invite, error = $bindable('') }: { invite?: string; error?: string } = $props();
  let list = $state<Provider[]>([]), going = $state(false);

  onMount(async () => {
    try { list = await api<Provider[]>('GET', '/sign-in'); } catch (e) { error ||= message(e); }
  });
  async function go(id: number) {
    going = true; error = '';
    try { location.href = (await api<{ url: string }>('POST', `/sign-in/${id}/start`, { invite })).url; } catch (e) { error = message(e); going = false; }
  }
</script>

{#if list.length}
  <div class="services">
    {#each list as { id, name } (id)}<button class="button" type="button" disabled={going} onclick={() => go(id)}>Continue with {name}</button>{/each}
  </div>
{/if}
