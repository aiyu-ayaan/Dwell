<script lang="ts">
  import { api, message, type App, type Person } from '../lib/api';
  import { download } from '../lib/csv';
  import { note } from '../lib/toast.svelte';
  import { country, dayName, duration, number, PLATFORM, PLATFORMS, sayGets, sayEvent, sayField, when, deviceWords } from '../lib/words';
  import type { Context } from './Shell.svelte';
  import AppTag from './AppTag.svelte';
  import Counted from './Counted.svelte';
  import Confirm from './Confirm.svelte';
  import Icon from './Icon.svelte';
  import Plat from './Plat.svelte';
  let { data, id, from, platform, to }: Context & { data: Person; id: string; from: App } = $props();
  let picked = $state<string>(), asTable = $state(false), busy = $state(false), confirm: Confirm;
  const short = $derived(id.slice(0, 8)), mayChange = $derived(from.role !== 'viewer');
  const days = $derived.by(() => { const list = []; for (let d = Date.parse(data.from); d <= Date.parse(data.to); d += 86_400_000) list.push(new Date(d).toISOString().slice(0, 10)); return list; });
  const lanes = $derived(PLATFORMS.filter(p => (!platform || p === platform) && data.days.some(d => d.platform === p)));
  const minutesMap = $derived(new Map(data.days.map(d => [`${d.day}:${d.platform}`, d.minutes])));
  const minutes = (day: string, p: string) => minutesMap.get(`${day}:${p}`);
  const laneRows = $derived(lanes.map(p => ({ platform: p, cells: days.map(day => ({ day, minutes: minutesMap.get(`${day}:${p}`) })) })));
  const most = $derived(Math.max(1, ...data.days.map(d => d.minutes)));
  const events = $derived(data.events.filter(e => (!platform || e.platform === platform) && (!picked || e.day === picked)));
  const byDay = $derived([...new Set(events.map(e => e.day))].map(day => ({ day, list: events.filter(e => e.day === day) })));
  const place = (d: Person['devices'][number]) => [d.city && `near ${d.city}`, d.country && country(d.country)].filter(Boolean).join(', ');
  const extras = (text: string) => { try { return Object.entries(JSON.parse(text) as Record<string, unknown>).map(([k, v]) => { const f = data.fields.find(f => f.key === k); return `${f?.name ?? sayEvent(k)}: ${sayField(v, f?.unit)}`; }).join(', '); } catch { return ''; } };
  async function save() {
    busy = true;
    try { download(`dwell-person-${short}.json`, JSON.stringify(await api('GET', `/apps/${from.id}/people/${id}/export`), null, 2), 'application/json'); note('Downloaded. The change log says so'); } catch (e) { note(message(e)); }
    busy = false;
  }
  const remove = () => confirm.show({
    title: 'Delete this person', type: short, yes: 'Delete this person', text: `This deletes everything ${from.name} knows about ${data.user ?? `the visitor ${short}`}:`,
    lost: ['Everything they did, on every day', `${data.devices.length === 1 ? 'The device' : `${data.devices.length} devices`} and the places`, `${data.feedback.length === 1 ? '1 piece' : `${data.feedback.length} pieces`} of feedback`, 'What they agreed to. If they open the app again, they are a new visitor'],
    act: async () => { await api('DELETE', `/apps/${from.id}/people/${id}`, { confirm: short }); location.assign(to('/people/')); },
  });
  function step(e: KeyboardEvent, i: number) {
    const parent = (e.currentTarget as HTMLElement).parentElement;
    if (!parent) return;
    const last = parent.children.length - 1;
    const next = e.key === 'ArrowLeft' ? i - 1 : e.key === 'ArrowRight' ? i + 1 : e.key === 'Home' ? 0 : e.key === 'End' ? last : -1;
    if (next < 0 || next > last) return;
    e.preventDefault();
    (parent.children[next] as HTMLElement | undefined)?.focus();
  }
</script>

<div class="line"><div class="meta"><AppTag app={from} /><strong>{data.user ?? 'Unknown visitor'}</strong><span>Number <code>{id}</code></span>{#if data.devices[0] && place(data.devices[0])}<span>Last {place(data.devices[0])}</span>{/if}</div>
  {#if mayChange}<div class="actions"><button type="button" class="button" disabled={busy} aria-busy={busy} onclick={save}>{busy ? 'Downloading…' : 'Download everything'}</button><button type="button" class="button danger" onclick={remove}>Delete person</button></div>{/if}</div>
<section class="card">
  <dl class="facts"><div><dt>First seen</dt><dd>{when(new Date(data.first).toISOString())}</dd></div><div><dt>Last active</dt><dd>{when(new Date(data.last).toISOString())}</dd></div><div><dt>Days used, out of {days.length}</dt><dd>{number(new Set(data.days.map(d => d.day)).size)}</dd></div><div><dt>Time used</dt><dd>{duration(data.minutes * 60)}</dd></div></dl>
  <header class="line"><div><h2>When they used what</h2><p class="soft small">Minutes per day. Select a day to see what they did.</p></div><button type="button" class="link" onclick={() => (asTable = !asTable)}>{asTable ? 'Show as chart' : 'Show as table'}</button></header>
  {#if !lanes.length}<p class="soft">Nothing in these days.</p>
  {:else if asTable}<div class="scroll tall"><table><thead><tr><th>Day</th>{#each lanes as p (p)}<th class="r">{PLATFORM[p]}, min</th>{/each}</tr></thead><tbody>{#each days as d (d)}<tr><td>{dayName(d)}</td>{#each lanes as p (p)}<td class="r">{minutes(d, p)?.toFixed(1) ?? ''}</td>{/each}</tr>{/each}</tbody></table></div>
  {:else}<div class="lanes-chart">{#each laneRows as row (row.platform)}<div class="lane" style:--c="var(--{row.platform})"><Plat on={row.platform} />
      <div class="days" role="group" aria-label="{PLATFORM[row.platform]}, minutes per day" style:--n={days.length}>{#each row.cells as cell, i (cell.day)}<button type="button" aria-pressed={picked === cell.day} tabindex={i === days.length - 1 ? 0 : -1} aria-label="{dayName(cell.day)}, {cell.minutes === undefined ? 'not used' : `${cell.minutes.toFixed(1)} minutes`}" title="{dayName(cell.day)}: {cell.minutes === undefined ? 'not used' : `${cell.minutes.toFixed(1)} min`}" onclick={() => (picked = picked === cell.day ? undefined : cell.day)} onkeydown={e => step(e, i)}>{#if cell.minutes !== undefined}<i style:height="{cell.minutes / most * 78}%"></i>{/if}</button>{/each}</div></div>{/each}
      <div class="lane" aria-hidden="true"><span></span><div class="axis">{#each [0, .25, .5, .75] as k (k)}<span style:left="{k * 100}%">{dayName(days[Math.floor(k * days.length)]).slice(4)}</span>{/each}</div></div></div>{/if}
  <Counted of={['used', 'spent']} />
</section>
<div class="row32">
  <section class="card"><header class="line"><h2>What they did</h2><select aria-label="Day" bind:value={() => picked ?? '', v => (picked = v || undefined)}><option value="">All days</option>{#each days.toReversed().filter(d => data.days.some(x => x.day === d)) as d (d)}<option value={d}>{dayName(d)}</option>{/each}</select></header>
    {#each byDay as g (g.day)}<h3 class="day">{dayName(g.day)}</h3><ul class="events">{#each g.list as e (e.id)}<li><span class="dot"><Icon name={e.platform} /><span class="sr">{PLATFORM[e.platform]}</span></span><span>{sayEvent(e.name, from)}<small class="soft">{[`Version ${e.version}`, extras(e.props)].filter(Boolean).join('. ')}</small></span><time class="soft small" datetime={new Date(e.at).toISOString()}>{new Date(e.at).toLocaleTimeString('en-GB', { hour: '2-digit', minute: '2-digit' })}</time></li>{/each}</ul>{:else}<p class="soft">Nothing on this day.</p>{/each}
    {#if data.events.length === 500}<footer>These are the newest 500.</footer>{/if}</section>
  <div class="stack">
    <section class="card"><header><h2>Devices</h2></header><ul class="rows">{#each data.devices as d (d.install + d.platform)}<li><div class="line"><Plat on={d.platform} /><span>{d.version}</span></div><div class="soft small">{when(new Date(d.first).toISOString())} to {when(new Date(d.last).toISOString())}{place(d) ? `. Last ${place(d)}` : ''}</div></li>{/each}</ul></section>
    <section class="card"><header><h2>What they get in the app</h2><p class="soft small">On the device they used last</p></header>{#if data.controls.length}<ul class="rows">{#each data.controls as c (c.key)}<li class="line"><a href="/controls/?app={from.id}&key={c.key}">{c.name}</a><span class={['chip', c.value === true && 'on']}>{sayGets(c).slice(0, 40)}</span></li>{/each}</ul>{:else}<p class="soft">{from.name} has no controls.</p>{/if}</section>
    <section class="card"><header><h2>Feedback</h2></header>{#if data.feedback.length}<ul class="rows">{#each data.feedback as f (f.id)}<li><p>{f.message || `Rated ${f.score} of 5`}</p><div class="meta"><Plat on={f.platform} text="{PLATFORM[f.platform]} {f.version}" />{#each deviceWords(f) as part, i (i)}<span>{part}</span>{/each}<span>{when(f.at)}</span></div></li>{/each}</ul>{:else}<p class="soft">They wrote nothing.</p>{/if}</section>
    <section class="card"><header><h2>What they allowed</h2></header>{#if data.consent.length}<ul class="rows">{#each data.consent as c (c.install + c.purpose)}<li class="line"><Plat on={c.platform} text="{sayEvent(c.purpose)}, {PLATFORM[c.platform]}" /><span class={['chip', c.agreed && 'on']}>{c.agreed ? 'Agreed' : 'Refused'}</span></li>{/each}</ul>{:else}<p class="soft">Nothing is known. The app has not sent it.</p>{/if}</section>
  </div>
</div>
<Confirm bind:this={confirm!} />
