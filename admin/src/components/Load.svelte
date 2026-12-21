<!-- Reads numbers and keeps them fresh. Shows waiting and failing, the page inside shows only numbers. -->
<script lang="ts" generics="T">
  import { untrack, type Snippet } from 'svelte';
  import { api, Failed, message } from '../lib/api';
  import { live } from '../lib/live.svelte';
  import Blank from './Blank.svelte';
  let { path, every = 30, small = false, children }: { path: string; every?: number; small?: boolean; children: Snippet<[T, () => Promise<void>]> } = $props();
  let data = $state.raw<{ path: string; value: T }>(), error = $state(''), busy = $state(false), latest = 0;

  async function load() {
    const mine = ++latest, wanted = path;
    busy = data?.path !== wanted;
    try {
      const value = await api<T>('GET', wanted);
      if (mine !== latest) return; // the choice changed meanwhile
      data = { path: wanted, value }; error = '';
      if (every) { live.at = new Date().toLocaleTimeString('en-GB', { hour: '2-digit', minute: '2-digit' }); live.off = false; }
    } catch (e) {
      if (mine !== latest) return;
      if (e instanceof Failed && e.status === 401) return location.replace('/sign-in/');
      if (data?.path !== wanted) { data = undefined; error = message(e); } // numbers of another choice would be wrong here
      else live.off = true;
    }
    busy = false;
  }
  // load() reads what it writes itself, which must not start it again.
  $effect(() => { void path; untrack(load); if (!every) return; const t = setInterval(() => { if (!document.hidden) load(); }, every * 1000); return () => clearInterval(t); });
</script>

{#if data}<div class={['stack', busy && 'busy']} aria-busy={busy}>{@render children(data.value, load)}</div>
{:else if error && small}<p class="bad" role="alert">{error}</p>
{:else if error}<Blank icon="warn" title="This did not load" text="{error} Nothing is lost, Dwell keeps saving what people do."><button class="button main" onclick={load}>Try again</button></Blank>
{:else if small}<p class="soft" role="status">Loading</p>
{:else}<div class="skeleton" role="status"><span class="sr">Loading</span><i></i><i></i><i></i></div>{/if}
