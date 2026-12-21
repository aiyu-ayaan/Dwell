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
  import Icon from './Icon.svelte';
  let { path, every = 30, small = false, children }: { path: string; every?: number; small?: boolean; children: Snippet<[T, () => Promise<void>]> } = $props();
  // svelte-ignore state_referenced_locally -- only the start, load() follows the path
  let data = $state.raw<{ path: string; value: T } | undefined>(seen.has(path) ? { path, value: seen.get(path) as T } : undefined);
  let error = $state('');
  let staleError = $state('');
  let busy = $state(false);
  let latest = 0;
  let lastLoadedAt = 0;

  async function load() {
    const mine = ++latest, wanted = path;
    busy = data?.path !== wanted;
    try {
      const value = await api<T>('GET', wanted);
      if (mine !== latest) return; // the choice changed meanwhile
      data = { path: wanted, value };
      error = '';
      staleError = '';
      lastLoadedAt = Date.now();
      if (seen.size > 50) seen.clear();
      seen.set(wanted, value);
      if (every) { live.at = new Date().toLocaleTimeString('en-GB', { hour: '2-digit', minute: '2-digit' }); live.off = false; }
    } catch (e) {
      if (mine !== latest) return;
      if (e instanceof Failed && e.status === 401) return location.replace('/sign-in/');
      const msg = message(e);
      if (data?.path !== wanted) { data = undefined; error = msg; } // numbers of another choice would be wrong here
      else { staleError = msg; live.off = true; }
    }
    busy = false;
  }

  // load() reads what it writes itself, which must not start it again.
  $effect(() => {
    void path;
    untrack(load);
    if (!every) return () => { latest++; };

    const intervalMs = every * 1000;
    let timer: ReturnType<typeof setInterval> | undefined;

    const start = () => {
      if (timer || document.hidden) return;
      timer = setInterval(() => { if (!document.hidden) load(); }, intervalMs);
    };
    const stop = () => {
      if (!timer) return;
      clearInterval(timer);
      timer = undefined;
    };
    const onVisibility = () => {
      if (document.hidden) {
        stop();
      } else {
        if (Date.now() - lastLoadedAt >= intervalMs) load();
        start();
      }
    };

    start();
    document.addEventListener('visibilitychange', onVisibility);
    return () => {
      latest++;
      stop();
      document.removeEventListener('visibilitychange', onVisibility);
    };
  });
</script>

{#if data}
  <div class={['stack', busy && 'busy']} aria-busy={busy}>
    {#if staleError && !small}
      <div class="notice" role="status">
        <Icon name="warn" />
        <p>Showing earlier numbers. {staleError}</p>
        <button type="button" class="button" onclick={load}>Try again</button>
      </div>
    {/if}
    {@render children(data.value, load)}
  </div>
{:else if error && small}
  <div class="notice bad" role="alert">
    <Icon name="warn" />
    <p>{error}</p>
    <button type="button" class="button" onclick={load}>Try again</button>
  </div>
{:else if error}
  <Blank icon="warn" title="This did not load" text="{error} Nothing is lost, Dwell keeps saving what people do.">
    <button type="button" class="button main" onclick={load}>Try again</button>
  </Blank>
{:else if small}
  <div class="skeleton-inline" role="status" aria-label="Loading">
    <span class="sr">Loading</span>
    <span class="skel-bar skel-w-lg" aria-hidden="true"></span>
    <span class="skel-bar skel-w-md" aria-hidden="true"></span>
  </div>
{:else}
  <div class="skeleton" role="status" aria-label="Loading">
    <span class="sr">Loading</span>
    <div class="skel-card skel-hero" aria-hidden="true">
      <div class="skel-kpis">
        <span class="skel-bar skel-w-sm"></span>
        <span class="skel-bar skel-w-sm"></span>
        <span class="skel-bar skel-w-sm"></span>
        <span class="skel-bar skel-w-sm"></span>
      </div>
      <div class="skel-chart"></div>
    </div>
    <div class="skel-card" aria-hidden="true">
      <span class="skel-bar skel-w-md"></span>
      <span class="skel-bar skel-w-full"></span>
      <span class="skel-bar skel-w-lg"></span>
      <span class="skel-bar skel-w-md"></span>
    </div>
    <div class="skel-card" aria-hidden="true">
      <span class="skel-bar skel-w-md"></span>
      <span class="skel-bar skel-w-full"></span>
      <span class="skel-bar skel-w-lg"></span>
      <span class="skel-bar skel-w-md"></span>
    </div>
  </div>
{/if}
