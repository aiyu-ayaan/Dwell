<!-- Every page after sign-in. A link to another page changes only the content, so the menu stays and nothing starts again from empty.
     Astro's own router does not work together with the content security policy of this app. -->
<script lang="ts" module>
  import type { Component } from 'svelte';
  import Account from './Account.svelte';
  import Add from './Add.svelte';
  import Changes from './Changes.svelte';
  import Controls from './Controls.svelte';
  import Devices from './Devices.svelte';
  import Event from './Event.svelte';
  import Feedback from './Feedback.svelte';
  import Logins from './Logins.svelte';
  import Overview from './Overview.svelte';
  import People from './People.svelte';
  import Person from './Person.svelte';
  import Places from './Places.svelte';
  import Reports from './Reports.svelte';
  import SettingsApp from './SettingsApp.svelte';
  import SettingsApps from './SettingsApps.svelte';
  import Team from './Team.svelte';

  /** Each address also has a file in src/pages, so it can be opened directly. */
  const PAGES: Record<string, [Component, string]> = {
    '/': [Overview, 'Overview'], '/reports/': [Reports, 'Reports'], '/reports/event/': [Event, 'What people do'], '/devices/': [Devices, 'Devices'], '/places/': [Places, 'Places'],
    '/people/': [People, 'People'], '/people/person/': [Person, 'Person'], '/controls/': [Controls, 'Controls'], '/feedback/': [Feedback, 'Feedback'], '/add/': [Add, 'Add app'],
    '/settings/': [SettingsApps, 'Apps, settings'], '/settings/app/': [SettingsApp, 'App settings'], '/settings/team/': [Team, 'Team'], '/settings/logins/': [Logins, 'Login services'], '/settings/changes/': [Changes, 'Changes'], '/settings/account/': [Account, 'Your account'],
  };
</script>

<script lang="ts">
  import { onMount } from 'svelte';
  import { live, unsaved } from '../lib/live.svelte';
  import { note } from '../lib/toast.svelte';
  let { path }: { path: string } = $props();
  // svelte-ignore state_referenced_locally -- only the start
  let now = $state(path), visit = $state(0), shown = '';
  const View = $derived(PAGES[now][0]);
  const address = () => location.pathname + location.search;
  onMount(() => { shown = address(); });

  function open() {
    if (!PAGES[location.pathname]) return location.reload();
    now = location.pathname; visit++; shown = address(); live.at = ''; live.off = false;
    document.title = `${PAGES[now][1]}, Dwell`;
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
{#key visit}<View />{/key}
