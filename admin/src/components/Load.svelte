<!-- Reads numbers and keeps them fresh. Shows waiting and failing, the page inside shows only numbers. -->
<script lang="ts" module>
  /** What was shown before is there at once when somebody comes back, and new numbers follow. */
  const seen = new Map<string, unknown>();
</script>

<script lang="ts" generics="T">
  import { untrack, type Snippet } from 'svelte';
  import { api, Failed, message } from '../lib/api';
  import { live } from '../lib/live.svelte';
  import Blank from './Blank.svelte';
  let { path, every = 30, small = false, children }: { path: string; every?: number; small?: boolean; children: Snippet<[T, () => Promise<void>]> } = $props();
  // svelte-ignore state_referenced_locally -- only the start, load() follows the path
  let data = $state.raw<{ path: string; value: T } | undefined>(seen.has(path) ? { path, value: seen.get(path) as T } : undefined), error = $state(''), busy = $state(false), latest = 0;

  async function load() {
    const mine = ++latest, wanted = path;
    busy = data?.path !== wanted;
    try {
      const value = await api<T>('GET', wanted);
      if (mine !== latest) return; // the choice changed meanwhile
      data = { path: wanted, value }; error = '';
      if (seen.size > 50) seen.clear();
      seen.set(wanted, value);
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
  $effect(() => { void path; untrack(load); const t = every ? setInterval(() => { if (!document.hidden) load(); }, every * 1000) : undefined; return () => { latest++; clearInterval(t); }; });
</script>

{#if data}<div class={['stack', busy && 'busy']} aria-busy={busy}>{@render children(data.value, load)}</div>
{:else if error && small}<p class="bad" role="alert">{error}</p>
{:else if error}<Blank icon="warn" title="This did not load" text="{error} Nothing is lost, Dwell keeps saving what people do."><button class="button main" onclick={load}>Try again</button></Blank>
{:else if small}<p class="soft" role="status">Loading</p>
{:else}<div class="skeleton" role="status"><span class="sr">Loading</span><i></i><i></i><i></i></div>{/if}
