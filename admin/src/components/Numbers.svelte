<!-- Loads the report of one app and keeps it fresh. Overview and Reports show different parts of it. -->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import { api, message, type App, type Platform, type Report } from '../lib/api';
  import { PLATFORM } from '../lib/words';
  import Icon from './Icon.svelte';
  let { app, children }: { app: App; children: Snippet<[Report, Platform | undefined]> } = $props();
  let days = $state(30), platform = $state<Platform>(), report = $state<Report>(), shown = $state<Platform>(), error = $state(''), updated = $state('');
  let latest = 0;

  async function load() {
    const mine = ++latest, wanted = platform;
    try {
      const next = await api<Report>('GET', `/apps/${app.id}/report?days=${days}${wanted ? `&platform=${wanted}` : ''}`);
      if (mine !== latest) return; // the choice changed meanwhile
      report = next; shown = wanted; error = ''; updated = new Date().toLocaleTimeString('en-GB', { hour: '2-digit', minute: '2-digit' });
    } catch (e) { if (mine === latest) error = message(e); }
  }
  // Runs again when the days or the device change, and every 30 seconds while the page is seen.
  $effect(() => { void days; void platform; load(); const t = setInterval(() => { if (!document.hidden) load(); }, 30_000); return () => clearInterval(t); });
</script>

<div class="tools">
  {#if app.platforms.length > 1}
    <div class="pick" role="group" aria-label="Show only">
      <button aria-pressed={!platform} onclick={() => (platform = undefined)}>All</button>
      {#each app.platforms as p (p)}<button aria-pressed={platform === p} onclick={() => (platform = p)}><Icon name={p} />{PLATFORM[p]}</button>{/each}
    </div>
  {/if}
  <select bind:value={days} aria-label="Dates"><option value={7}>Last 7 days</option><option value={30}>Last 30 days</option><option value={90}>Last 90 days</option></select>
  {#if updated}<span class="soft small">{error ? `Not live. Numbers from ${updated}` : `Updated ${updated}`}</span>{/if}
</div>
{#if error}<div class="notice bad" role="alert"><p>{error} Nothing is lost, Dwell keeps saving what people do.</p><button class="button" onclick={load}>Try again</button></div>{/if}
{#if report}{@render children(report, shown)}{:else if !error}<p class="soft" role="status">Loading</p>{/if}
