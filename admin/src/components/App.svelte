<!-- Every page after sign-in. A link to another page changes only the content, so the menu stays and nothing starts again from empty.
     Astro's own router does not work together with the content security policy of this app. -->
<script lang="ts" module>
  import type { Component } from 'svelte';

  type PageLoader = () => Promise<{ default: Component }>;

  /** Each address also has a file in src/pages, so it can be opened directly. Loaded on demand so heavy views stay off the first bundle. */
  const PAGES: Record<string, [PageLoader, string]> = {
    '/': [() => import('./Overview.svelte'), 'Overview'],
    '/reports/': [() => import('./Reports.svelte'), 'Reports'],
    '/reports/event/': [() => import('./Event.svelte'), 'What people do'],
    '/devices/': [() => import('./Devices.svelte'), 'Devices'],
    '/places/': [() => import('./Places.svelte'), 'Places'],
    '/people/': [() => import('./People.svelte'), 'People'],
    '/people/person/': [() => import('./Person.svelte'), 'Person'],
    '/controls/': [() => import('./Controls.svelte'), 'Controls'],
    '/feedback/': [() => import('./Feedback.svelte'), 'Feedback'],
    '/add/': [() => import('./Add.svelte'), 'Add app'],
    '/settings/': [() => import('./SettingsApps.svelte'), 'Apps, settings'],
    '/settings/app/': [() => import('./SettingsApp.svelte'), 'App settings'],
    '/settings/team/': [() => import('./Team.svelte'), 'Team'],
    '/settings/logins/': [() => import('./Logins.svelte'), 'Login services'],
    '/settings/changes/': [() => import('./Changes.svelte'), 'Changes'],
    '/settings/account/': [() => import('./Account.svelte'), 'Your account'],
    '/settings/notifications/': [() => import('./Channels.svelte'), 'Notifications'],
    '/settings/agents/': [() => import('./Agents.svelte'), 'AI agents'],
  };

  /** Resolved route components cached for instant repeat navigation. */
  const loaded = new Map<string, Component>();
</script>

<script lang="ts">
  import { onMount } from 'svelte';
  import { live, unsaved } from '../lib/live.svelte';
  import { note } from '../lib/toast.svelte';
  let { path }: { path: string } = $props();
  // svelte-ignore state_referenced_locally -- only the start
  let now = $state(path), visit = $state(0), shown = '';
  // svelte-ignore state_referenced_locally -- only the start
  let View = $state.raw<Component | undefined>(loaded.get(path));
  let loadError = $state(false);
  let seq = 0;

  const address = () => location.pathname + location.search;

  async function loadRoute(target: string, bump: boolean) {
    const entry = PAGES[target];
    if (!entry) return location.reload();
    const mine = ++seq;
    const cached = loaded.get(target);
    if (cached) {
      now = target;
      View = cached;
      loadError = false;
      if (bump) visit++;
      document.title = `${entry[1]}, Dwell`;
      return;
    }
    loadError = false;
    try {
      const mod = await entry[0]();
      loaded.set(target, mod.default);
      if (mine !== seq) return;
      now = target;
      View = mod.default;
      if (bump) visit++;
      document.title = `${entry[1]}, Dwell`;
    } catch {
      if (mine !== seq) return;
      loadError = true;
    }
  }

  onMount(() => {
    shown = address();
    const initial = PAGES[location.pathname] ? location.pathname : now;
    void loadRoute(initial, false);
  });

  function open() {
    if (!PAGES[location.pathname]) return location.reload();
    shown = address();
    live.at = '';
    live.off = false;
    void loadRoute(location.pathname, true);
  }
  function click(e: MouseEvent) {
    const a = (e.target as Element).closest('a');
    if (!a || e.defaultPrevented || e.button || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey || a.target || a.hasAttribute('download') || a.origin !== location.origin || !PAGES[a.pathname]) return;
    if (a.hash && a.pathname + a.search === address()) { shown = address(); return; } // a place on this page
    e.preventDefault();
    if (unsaved.text) return note(unsaved.text);
    if (a.href !== location.href) history.pushState(null, '', a.href);
    open(); scrollTo(0, 0);
    // Somebody who cannot see the page hears that it changed.
    requestAnimationFrame(() => document.getElementById('main')?.focus({ preventScroll: true }));
  }
</script>

<svelte:window onclick={click} onbeforeunload={e => { if (unsaved.text) e.preventDefault(); }} onpopstate={() => { if (address() !== shown) open(); }} />
{#if loadError}
  <div class="app">
    <div class="side" aria-hidden="true"></div>
    <div>
      <header class="bar"></header>
      <main id="main" tabindex="-1">
        <section class="blank" role="alert">
          <h2>This page did not load</h2>
          <p class="soft">Check your connection or load the page again.</p>
          <button class="button main" onclick={() => location.reload()}>Load again</button>
        </section>
      </main>
    </div>
  </div>
{:else if View}
  {#key visit}<View />{/key}
{:else}
  <div class="app">
    <div class="side" aria-hidden="true"></div>
    <div>
      <header class="bar"></header>
      <main id="main" tabindex="-1">
        <div class="skeleton" role="status">
          <span class="sr">Loading</span>
          <div class="skel-card skel-hero">
            <div class="skel-kpis"><span class="skel-bar"></span><span class="skel-bar"></span><span class="skel-bar"></span><span class="skel-bar"></span></div>
            <div class="skel-chart"></div>
          </div>
          <div class="skel-card"><span class="skel-bar skel-w-md"></span><span class="skel-bar skel-w-full"></span><span class="skel-bar skel-w-lg"></span></div>
          <div class="skel-card"><span class="skel-bar skel-w-sm"></span><span class="skel-bar skel-w-full"></span><span class="skel-bar skel-w-md"></span></div>
        </div>
      </main>
    </div>
  </div>
{/if}
