<script lang="ts">
  import type { Places } from '../lib/api';
  import { country, number, percent, PLATFORM } from '../lib/words';
  import { theme } from '../lib/theme.svelte';
  import { WORLD, WORLD_OTHER } from '../lib/world';
  import type { Context } from './Shell.svelte';
  import Bars from './Bars.svelte';
  import Blank from './Blank.svelte';
  import Load from './Load.svelte';
  let { data, app, platform, query }: Context & { data: Places | null } = $props();
  let picked = $state<string>(), hint = $state<string>(), tip = $state<{ code: string; x: number; y: number }>(), map = $state<HTMLElement>(), back = $state<HTMLButtonElement>(), list = $state<HTMLElement>();
  const places = $derived(data?.places ?? []), count = $derived(new Map(places.map(p => [p.place, p.people])));
  const total = $derived(places.reduce((n, p) => n + p.people, 0) + (data?.small ?? 0) + (data?.unknown ?? 0));
  const open = $derived(picked && count.has(picked) ? picked : undefined);
  const shade = (code: string, light: boolean) => {
    const n = count.get(code);
    if (!n) return 'var(--none)';
    const t = .2 + .8 * Math.sqrt(n / places[0].people);
    const [from, to] = light ? [[228, 230, 236], [45, 48, 57]] : [[51, 53, 61], [230, 232, 236]];
    return `rgb(${from.map((a, i) => Math.round(a + (to[i] - a) * t))})`;
  };
  function pick(code: string | undefined) {
    const was = open; picked = code; tip = hint = undefined;
    requestAnimationFrame(() => (code ? back : list?.querySelector<HTMLElement>(`[data-code="${was}"]`))?.focus());
  }
  function move(e: PointerEvent) {
    const code = (e.target as SVGElement).dataset?.c, box = map!.getBoundingClientRect(), x = e.clientX - box.left;
    tip = code ? { code, x: Math.max(0, x > box.width / 2 ? x - 214 : x + 14), y: Math.max(0, e.clientY - box.top - 70) } : undefined;
  }
  const cities = (d: Places) => [...d.places.map(p => { const [city, region] = p.place.split('\n'); return { name: `Near ${city}`, note: region && region !== city ? region : undefined, people: p.people }; }),
    { name: 'Places with fewer than 10 people', note: undefined, people: d.small }, { name: 'City not known', note: undefined, people: d.unknown }].filter(p => p.people);
</script>

{#if !data || !total}<Blank icon="places" title="No places in these days" text="Dwell finds the place when somebody opens a connected app. Choose more days at the top." />
{:else}
  <p class="say">{#if places.length}People in {places.length === 1 ? 'one country' : `${places.length} countries`} use {app?.name ?? 'your apps'}{platform ? ` on ${PLATFORM[platform]}` : ''}. Most are in {country(places[0].place)} ({percent(places[0].people, total)}){#if places[1]}{' and '}{country(places[1].place)} ({percent(places[1].people, total)}){/if}.{:else}No country has 10 people yet, so none is named.{/if}</p>
  <section class="card"><header><h2>Where are your people?</h2><p class="soft small">{theme.resolved === 'light' ? 'Darker' : 'Lighter'} countries have more people. Select one to see its cities.</p></header>
    <div class="where">
      <!-- The list is the way in for keyboards and screen readers, so the shapes are for pointers only. -->
      <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
      <div class="map" bind:this={map} onpointermove={move} onpointerleave={() => (tip = undefined)} onclick={e => { const c = (e.target as SVGElement).dataset?.c; if (c && count.has(c)) pick(c); }}>
        <svg viewBox="0 0 1000 436" role="img" aria-label="World map. The list beside it has the same numbers.">{#each WORLD_OTHER as d, i (i)}<path {d} fill="var(--none)" />{/each}{#each Object.entries(WORLD) as [c, d] (c)}<path data-c={c} {d} fill={shade(c, theme.resolved === 'light')} class={[count.has(c) && 'some', (c === open || c === hint) && 'open']} />{/each}</svg>
        {#if tip}<div class="tip" style:left="{tip.x}px" style:top="{tip.y}px"><strong>{country(tip.code)}</strong><div><span>{count.has(tip.code) ? `${number(count.get(tip.code)!)} people` : 'Nobody, or fewer than 10'}</span>{#if count.has(tip.code)}<b>{percent(count.get(tip.code)!, total)}</b>{/if}</div></div>{/if}
        <div class="scale" aria-hidden="true"><span>Fewer</span><i></i><span>More</span><span class="none"></span><span>Nobody, or fewer than 10</span></div>
      </div>
      <div bind:this={list}>
        {#if open}
          <button class="button" bind:this={back} onclick={() => pick(undefined)}>Back to all countries</button>
          <h3>{country(open)}, {number(count.get(open)!)} people</h3>
          <Load path="/reports/places?{query}&country={open}" small>{#snippet children(d: Places)}{#if d.places.length}<Bars total={count.get(open)!} rows={cities(d)} />{:else}<p class="soft">There are too few people in any one city to show it.</p>{/if}{/snippet}</Load>
        {:else}
          <h3>All countries</h3>
          <ul class="bars countries">{#each places as p (p.place)}<li><button data-code={p.place} onclick={() => pick(p.place)} onmouseenter={() => (hint = p.place)} onmouseleave={() => (hint = undefined)}><i style:width="{p.people / places[0].people * 100}%"></i><span>{country(p.place)}</span><b>{number(p.people)}</b><span class="soft">{percent(p.people, total)}</span></button></li>{/each}</ul>
          {#if data.small || data.unknown}<Bars {total} rows={[{ name: 'Countries with fewer than 10 people', people: data.small }, { name: 'Not known', people: data.unknown }].filter(p => p.people)} />{/if}
        {/if}
        <p class="soft small">Places with fewer than 10 people are not named, so that nobody can be picked out. A person counts in the place where they were on most days.</p>
      </div>
    </div>
    <footer>Dwell looks this up from the internet address when an app connects, and does not keep the address. The country is reliable. The city is only near, and can be wrong. Someone using a VPN appears somewhere else. <a href="https://db-ip.com" rel="noreferrer">IP Geolocation by DB-IP</a></footer></section>
{/if}
