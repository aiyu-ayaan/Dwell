<script lang="ts" module>
  import { WORLD, WORLD_OTHER } from '../lib/world';
  const WORLD_COUNTRIES = Object.entries(WORLD);
</script>

<script lang="ts">
  import { tick } from 'svelte';
  import { api, message, type Places } from '../lib/api';
  import { country, number, percent, PLATFORM } from '../lib/words';
  import { theme } from '../lib/theme.svelte';
  import type { Context } from './Shell.svelte';
  import Bars from './Bars.svelte';
  import Counted from './Counted.svelte';
  import Blank from './Blank.svelte';
  import Icon from './Icon.svelte';
  import Load from './Load.svelte';

  let { data, app, platform, query }: Context & { data: Places | null } = $props();
  let picked = $state<string>();
  let hint = $state<string>();
  let tip = $state<{ code: string; x: number; y: number }>();
  let map = $state<HTMLElement>();
  let back = $state<HTMLButtonElement>();
  let list = $state<HTMLElement>();
  let mapRect: DOMRect | undefined;
  let showFew = $state(false), few = $state.raw<string[]>(), fewError = $state('');
  // Asked for only when somebody wants to see them, and again with every fresh number or other choice at the top.
  $effect(() => {
    void data;
    if (!showFew) return;
    const path = `/reports/places?${query}&small=true`;
    let old = false;
    api<Places | null>('GET', path).then(d => { if (!old) { few = [...d?.small_places ?? []].sort((a, b) => country(a).localeCompare(country(b))); fewError = ''; } }, e => { if (!old) { few = undefined; fewError = message(e); } });
    return () => { old = true; };
  });
  const fewOnMap = $derived(new Set(showFew && data?.small ? few : []));

  const places = $derived(data?.places ?? []);
  const count = $derived(new Map(places.map(p => [p.place, p.people])));
  const total = $derived(places.reduce((n, p) => n + p.people, 0) + (data?.small ?? 0) + (data?.unknown ?? 0));
  const open = $derived(picked && count.has(picked) ? picked : undefined);

  const shades = $derived.by(() => {
    const mapShades = new Map<string, string>();
    const max = places[0]?.people ?? 0;
    if (!max) return mapShades;
    const light = theme.resolved === 'light';
    const [from, to] = light ? [[228, 230, 236], [45, 48, 57]] : [[51, 53, 61], [230, 232, 236]];
    for (const p of places) {
      const t = 0.2 + 0.8 * Math.sqrt(p.people / max);
      mapShades.set(p.place, `rgb(${from.map((a, i) => Math.round(a + (to[i] - a) * t))})`);
    }
    return mapShades;
  });

  async function pick(code: string | undefined) {
    const was = open;
    picked = code;
    tip = hint = undefined;
    await tick();
    if (code) back?.focus();
    else if (was) list?.querySelector<HTMLElement>(`[data-code="${was}"]`)?.focus();
  }

  function clearRect() {
    mapRect = undefined;
  }

  function enter() {
    mapRect = map?.getBoundingClientRect();
  }

  function leave() {
    tip = undefined;
    mapRect = undefined;
  }

  function move(e: PointerEvent) {
    const code = (e.target as SVGElement).dataset?.c;
    if (!code) { tip = undefined; return; }
    if (!mapRect && map) mapRect = map.getBoundingClientRect();
    if (!mapRect) return;
    const x = e.clientX - mapRect.left;
    const y = e.clientY - mapRect.top;
    const maxX = Math.max(0, mapRect.width - 204);
    const maxY = Math.max(0, mapRect.height - 76);
    tip = {
      code,
      x: Math.max(0, Math.min(maxX, x > mapRect.width / 2 ? x - 214 : x + 14)),
      y: Math.max(0, Math.min(maxY, y - 70)),
    };
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === 'Escape' && open) {
      e.preventDefault();
      pick(undefined);
    }
  }

  const cities = (d: Places) => [
    ...d.places.map(p => {
      const [city, region] = p.place.split('\n');
      return { name: `Near ${city}`, note: region && region !== city ? region : undefined, people: p.people };
    }),
    { name: 'Places with fewer than 10 people', note: undefined, people: d.small },
    { name: 'City not known', note: undefined, people: d.unknown },
  ].filter(p => p.people);
</script>

<svelte:window onresize={clearRect} onscroll={clearRect} onkeydown={onKey} />

{#if !data || !total}
  <Blank icon="places" title="No places in these days" text="Dwell finds the place when somebody opens a connected app. Choose more days at the top." />
{:else}
  <p class="say">{#if places.length}People in {places.length === 1 ? 'one country' : `${places.length} countries`} use {app?.name ?? 'your apps'}{platform ? ` on ${PLATFORM[platform]}` : ''}. Most are in {country(places[0].place)} ({percent(places[0].people, total)}){#if places[1]}{' and '}{country(places[1].place)} ({percent(places[1].people, total)}){/if}.{:else}No country has 10 people yet, so none is named.{/if}</p>
  <section class="card">
    <header>
      <h2>Where are your people?</h2>
      <p class="soft small">{theme.resolved === 'light' ? 'Darker' : 'Lighter'} countries have more people. Select one to see its cities.</p>
    </header>
    <div class="where">
      <!-- The list is the way in for keyboards and screen readers, so the shapes are for pointers only. -->
      <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
      <div class="map" bind:this={map} onpointerenter={enter} onpointermove={move} onpointerleave={leave} onclick={e => { const c = (e.target as SVGElement).dataset?.c; if (c && count.has(c)) pick(c); }}>
        <svg viewBox="0 0 1000 436" role="img" aria-label="World map. The list beside it has the same numbers.">
          {#each WORLD_OTHER as d, i (i)}<path {d} fill="var(--none)" />{/each}
          {#each WORLD_COUNTRIES as [c, d] (c)}<path data-c={c} {d} fill={shades.get(c) ?? (fewOnMap.has(c) ? 'var(--few)' : 'var(--none)')} class={[count.has(c) && 'some', (c === open || c === hint) && 'open']} />{/each}
        </svg>
        {#if tip}
          <div class="tip" style:left="{tip.x}px" style:top="{tip.y}px">
            <strong>{country(tip.code)}</strong>
            <div>
              <span>{count.has(tip.code) ? `${number(count.get(tip.code)!)} people` : fewOnMap.has(tip.code) ? 'A few people' : few && showFew ? 'Nobody' : 'Nobody, or fewer than 10'}</span>
              {#if count.has(tip.code)}<b>{percent(count.get(tip.code)!, total)}</b>{/if}
            </div>
          </div>
        {/if}
        <div class="scale" aria-hidden="true"><span>Fewer</span><i></i><span>More</span>{#if fewOnMap.size}<span class="none few"></span><span>A few</span><span class="none"></span><span>Nobody</span>{:else}<span class="none"></span><span>Nobody, or fewer than 10</span>{/if}</div>
      </div>
      <div bind:this={list}>
        {#if open}
          <button type="button" class="button" bind:this={back} onclick={() => pick(undefined)}><Icon name="back" />Back to all countries</button>
          <h3>{country(open)}, {number(count.get(open)!)} people</h3>
          <Load path="/reports/places?{query}&country={open}" every={0} small>
            {#snippet children(d: Places)}
              {#if d.places.length}<Bars total={count.get(open)!} rows={cities(d)} />{:else}<p class="soft">There are too few people in any one city to show it.</p>{/if}
            {/snippet}
          </Load>
        {:else}
          <h3>All countries</h3>
          <ul class="bars countries">
            {#each places as p (p.place)}
              <li>
                <button
                  type="button"
                  data-code={p.place}
                  onclick={() => pick(p.place)}
                  onmouseenter={() => (hint = p.place)}
                  onmouseleave={() => { if (hint === p.place) hint = undefined; }}
                  onfocus={() => (hint = p.place)}
                  onblur={() => { if (hint === p.place) hint = undefined; }}
                >
                  <i style:width="{p.people / places[0].people * 100}%"></i>
                  <span>{country(p.place)}</span>
                  <b>{number(p.people)}</b>
                  <span class="soft">{percent(p.people, total)}</span>
                </button>
              </li>
            {/each}
          </ul>
          {#if data.small || data.unknown}<Bars {total} rows={[{ name: 'Countries with fewer than 10 people', people: data.small }, { name: 'Not known', people: data.unknown }].filter(p => p.people)} />{/if}
          {#if data.small}
            <button type="button" class="button" aria-expanded={showFew} aria-controls="few" onclick={() => (showFew = !showFew)}>{showFew ? 'Hide' : 'Show'} the countries with fewer than 10</button>
            <div id="few" hidden={!showFew}>
              {#if fewError}<p class="bad" role="alert">{fewError}</p>
              {:else if few}<p class="soft small">{few.length === 1 ? 'One country' : `${few.length} countries`}, {number(data.small)} people together. In the order of the alphabet, without a number for each.</p><ul class="few">{#each few as c (c)}<li>{country(c)}</li>{/each}</ul>
              {:else}<p class="soft small" role="status">Loading</p>{/if}
            </div>
          {/if}
        {/if}
        {#if open || !data.small}<p class="soft small">Places with fewer than 10 people are not named, so that nobody can be picked out.</p>{/if}
      </div>
    </div>
    <footer>Dwell looks this up from the internet address when an app connects, and does not keep the address. The country is reliable. The city is only near, and can be wrong. Someone using a VPN appears somewhere else. <a href="https://db-ip.com" rel="noreferrer">IP Geolocation by DB-IP</a></footer>
    <Counted of={['people', 'place']} />
  </section>
{/if}

<style>
  #few { display: grid; gap: .5rem; } #few[hidden] { display: none; }
  .few:is(ul) { columns: 2; column-gap: 1.25rem; } .few li { padding: .2rem 0; break-inside: avoid; overflow-wrap: anywhere; }
  .scale .few { background: var(--few); } .scale .none + span + .none { margin-left: .25rem; }
  /* The list is longer than the map, so the map stays in view beside it. */
  @media (min-width: 72.01rem) { .map { position: sticky; top: calc(var(--bar-h) + var(--s4)); } }
</style>
