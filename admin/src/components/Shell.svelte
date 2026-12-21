<!-- The frame of every page after sign-in: menu, app switcher, account, and the bar with the choices. Pages get what everybody needs through `children`. -->
<script lang="ts" module>
  export type Context = {
    me: Me; apps: App[]; app: App | undefined; owner: boolean; reload: () => Promise<void>;
    /** What is chosen at the top. `query` is the same for a request, for example "days=30&app=4". */
    days: number; platform: Platform | undefined; platforms: Platform[]; query: string;
    /** An address in this app that keeps the choices. */
    to: (path: string, app?: number) => string;
  };
  /** From the page before, so the menu is there at once. */
  let kept: { me: Me; apps: App[] } | undefined;
</script>

<script lang="ts">
  import { onMount, type Snippet } from 'svelte';
  import { api, Failed, message, type App, type Me, type Platform } from '../lib/api';
  import { live } from '../lib/live.svelte';
  import { setTheme, theme, type ThemeChoice } from '../lib/theme.svelte';
  import { toast } from '../lib/toast.svelte';
  import { number, PLATFORM, PLATFORMS } from '../lib/words';
  import Blank from './Blank.svelte';
  import Icon, { type IconName } from './Icon.svelte';
  import Mark from './Mark.svelte';
  /** `filters`: this page is about days and devices. `crumbs` stand before the title. */
  let { page, title, lead = '', filters = false, crumbs = [], children, actions }: { page: string; title: string; lead?: string; filters?: boolean; crumbs?: { name: string; href: string }[]; children: Snippet<[Context]>; actions?: Snippet<[Context]> } = $props();

  const GROUPS: { name: string; links: { id: IconName; name: string; href: string; /** What developers and other products call it. */ dev?: string }[] }[] = [
    { name: 'Understand', links: [{ id: 'overview', name: 'Overview', href: '/' }, { id: 'reports', name: 'Reports', href: '/reports/' }, { id: 'devices', name: 'Devices', href: '/devices/' }, { id: 'places', name: 'Places', href: '/places/' }, { id: 'people', name: 'People', href: '/people/' }] },
    { name: 'Act', links: [{ id: 'controls', name: 'Controls', href: '/controls/', dev: 'Remote config' }, { id: 'feedback', name: 'Feedback', href: '/feedback/' }] },
    { name: 'Set up', links: [{ id: 'settings', name: 'Settings', href: '/settings/' }] },
  ];
  // What belongs to one app keeps the chosen app in its address, so it can be shared.
  const SCOPED = GROUPS[0].links.concat(GROUPS[1].links).map(l => l.id as string);
  const THEMES: { value: ThemeChoice; icon: IconName; label: string }[] = [
    { value: 'system', icon: 'monitor', label: 'Auto' },
    { value: 'light', icon: 'sun', label: 'Light' },
    { value: 'dark', icon: 'moon', label: 'Dark' },
  ];
  let me = $state(kept?.me), apps = $state<App[]>(kept?.apps ?? []), error = $state(''), menu = $state(false), chosen = $state<number>(), days = $state(30), device = $state<Platform>();
  let switcher = $state<HTMLDetailsElement>(), account = $state<HTMLDetailsElement>(), opener = $state<HTMLButtonElement>(), closer = $state<HTMLButtonElement>();
  const app = $derived(apps.find(a => a.id === chosen)), owner = $derived(me?.member.role === 'owner');
  const news = $derived((app ? [app] : apps).reduce((n, a) => n + a.open_feedback, 0));
  const platforms = $derived(PLATFORMS.filter(p => (app ? [app] : apps).some(a => a.platforms.includes(p))));
  const platform = $derived(device && platforms.includes(device) ? device : undefined);
  const query = $derived(`days=${days}${app ? `&app=${app.id}` : ''}${platform ? `&platform=${platform}` : ''}`);
  const here = $derived(SCOPED.includes(page) ? GROUPS.flatMap(g => g.links).find(l => l.id === page)!.href : '/');
  const themeOptions = $derived(THEMES.map(t => ({
    ...t,
    hint: t.value === 'system' ? `Auto (${theme.resolved === 'dark' ? 'Dark' : 'Light'})` : t.label,
    ariaLabel: t.value === 'system' ? `Auto (${theme.resolved === 'dark' ? 'Dark' : 'Light'})` : `${t.label} theme`,
  })));
  function stepGroup(e: KeyboardEvent) {
    const k = e.key;
    if (k !== 'ArrowLeft' && k !== 'ArrowRight' && k !== 'Home' && k !== 'End') return;
    const buttons = Array.from((e.currentTarget as HTMLElement).parentElement?.querySelectorAll<HTMLButtonElement>('button') ?? []);
    const i = buttons.indexOf(e.currentTarget as HTMLButtonElement);
    if (i < 0 || buttons.length < 2) return;
    e.preventDefault();
    const next = k === 'ArrowRight' ? (i + 1) % buttons.length
      : k === 'ArrowLeft' ? (i - 1 + buttons.length) % buttons.length
      : k === 'Home' ? 0 : buttons.length - 1;
    buttons[next]?.focus();
  }
  function stepTheme(e: KeyboardEvent, i: number) {
    const k = e.key;
    const next = k === 'ArrowRight' || k === 'ArrowDown' ? (i + 1) % THEMES.length
      : k === 'ArrowLeft' || k === 'ArrowUp' ? (i - 1 + THEMES.length) % THEMES.length
      : k === 'Home' ? 0 : k === 'End' ? THEMES.length - 1 : -1;
    if (next < 0) return;
    e.preventDefault();
    setTheme(THEMES[next].value);
    const radios = (e.currentTarget as HTMLElement).parentElement?.querySelectorAll<HTMLButtonElement>('[role="radio"]');
    radios?.[next]?.focus();
  }
  function to(path: string, id = chosen): string {
    const q = new URLSearchParams();
    if (id) q.set('app', String(id)); if (days !== 30) q.set('days', String(days)); if (platform) q.set('platform', platform);
    return q.size ? `${path}${path.includes('?') ? '&' : '?'}${q}` : path;
  }
  /** What else stands in the address stays, for example which person this page is about. */
  function choose(d: number, p: Platform | undefined) {
    days = d; device = p;
    const q = new URLSearchParams(location.search); for (const own of ['app', 'days', 'platform']) q.delete(own);
    history.replaceState(null, '', to(q.size ? `${location.pathname}?${q}` : location.pathname) + location.hash);
  }
  const said = (a: App) => a.people === null ? a.platforms.map(p => PLATFORM[p]).join(', ') : a.connected.length ? `${number(a.people)} ${a.people === 1 ? 'person' : 'people'}` : 'Not connected yet';

  async function reload() {
    try {
      const [who, list] = await Promise.all([api<Me>('GET', '/me'), api<App[]>('GET', '/apps')]);
      // The apps with the most people get the three colours of the charts.
      [...list].sort((a, b) => (b.people ?? 0) - (a.people ?? 0) || a.id - b.id).forEach((a, i) => (a.tone = i % 3 + 1));
      me = who; apps = list; error = ''; kept = { me: who, apps: list };
    } catch (e) { if (e instanceof Failed && e.status === 401) location.replace('/sign-in/'); else error = message(e); }
  }
  async function leave() { try { await api('POST', '/sign-out'); location.replace('/sign-in/'); } catch (e) { error = message(e); } }
  function show(open: boolean) { menu = open; requestAnimationFrame(() => (open ? closer : opener)?.focus()); }
  function read() {
    const q = new URLSearchParams(location.search), d = Number(q.get('days')), p = q.get('platform') as Platform;
    if (q.get('app')) chosen = Number(q.get('app')); if ([7, 90].includes(d)) days = d; if (PLATFORMS.includes(p)) device = p;
  }
  if (kept) read(); // before the page asks for its numbers
  onMount(() => { read(); reload(); });
</script>

<!-- A page kept by the browser would still show everything after signing out. -->
<svelte:window onpageshow={e => { if (e.persisted) location.reload(); }}
  onclick={e => { for (const d of [switcher, account]) if (d && !d.contains(e.target as Node)) d.open = false; }}
  onkeydown={e => { if (e.key !== 'Escape') return; for (const d of [switcher, account]) if (d?.open) { d.open = false; d.querySelector('summary')?.focus(); return; } if (menu) show(false); }} />

<a class="skip" href="#main">Skip to content</a>
<div class="app">
  <aside class={['side', menu && 'shown']} id="side">
    <button class="button menu" bind:this={closer} aria-label="Close menu" onclick={() => show(false)}><Icon name="close" /></button>
    {#if me}
      <details class="switch" bind:this={switcher}>
        <summary aria-label="App: {app?.name ?? 'All apps'}. Change app">
          {#if app}<Mark {app} />{:else}<span class="mark all" aria-hidden="true"><Icon name="apps" /></span>{/if}
          <span><strong>{app?.name ?? 'All apps'}</strong><small>{app ? said(app) : `${apps.length} ${apps.length === 1 ? 'app' : 'apps together'}`}</small></span>
          <Icon name="updown" />
        </summary>
        <div class="drop">
          <ul><li><a href={here} aria-current={app ? undefined : 'true'}><span class="mark all" aria-hidden="true"><Icon name="apps" /></span><span><strong>All apps</strong><small>Next to each other, and together</small></span>{#if !app}<Icon name="check" />{/if}</a></li></ul>
          <ul>{#each apps as a (a.id)}<li><a href={to(here, a.id)} aria-current={a === app ? 'true' : undefined}><Mark app={a} /><span><strong>{a.name}</strong><small>{said(a)}</small></span>{#if a === app}<Icon name="check" />{/if}</a></li>{/each}</ul>
          {#if owner}<a class="add" href="/add/"><Icon name="plus" />Add app</a>{/if}
        </div>
      </details>
      <nav aria-label="Main">
        {#each GROUPS as group (group.name)}
          <h2 id="nav-{group.name}">{group.name}</h2>
          <ul aria-labelledby="nav-{group.name}">
            {#each group.links as l (l.id)}
              <li><a href={SCOPED.includes(l.id) ? to(l.href) : l.href} aria-current={l.id === page ? 'page' : undefined}><Icon name={l.id} />{l.name}{#if l.dev}<small>{l.dev}</small>{/if}{#if l.id === 'feedback' && news}<span class="count">{news}<span class="sr"> new</span></span>{/if}</a></li>
            {/each}
          </ul>
        {/each}
      </nav>
      <details class="me" bind:this={account}>
        <summary aria-label="Your account: {me.member.name}"><span class="face" aria-hidden="true">{me.member.name.slice(0, 1).toUpperCase()}</span><span><strong>{me.member.name}</strong><small>{me.member.email}</small></span><Icon name="updown" /></summary>
        <div class="drop"><a class="add" href="/settings/account/">Your account</a><button class="add" onclick={leave}>Sign out</button></div>
      </details>
    {/if}
  </aside>
  <div>
    <header class="bar">
      <div class="bar-context">
        <button class="button menu" type="button" bind:this={opener} aria-label="Open menu" aria-expanded={menu} aria-controls="side" onclick={() => show(true)}><Icon name="menu" /></button>
        <nav class="crumb" aria-label="Breadcrumb">
          {#if me}
            <ol>
              {#if SCOPED.includes(page)}<li><span>{app?.name ?? 'All apps'}</span><Icon name="next" /></li>{/if}
              {#each crumbs as c, i (i)}<li><a href={c.href === here ? to(c.href) : c.href}>{c.name}</a><Icon name="next" /></li>{/each}
              <li class="crumb-current"><strong aria-current="page">{title}</strong></li>
            </ol>
          {/if}
        </nav>
        {#if me && live.at}
          <span class="bar-sep bar-sep-live" aria-hidden="true"></span>
          <span class={['live', live.off && 'off']} role="status" aria-atomic="true">
            {#if live.off}
              <Icon name="warn" /><span>Not live, numbers from <time>{live.at}</time></span>
            {:else}
              <span class="live-dot" aria-hidden="true"></span><span>Updated <time>{live.at}</time></span>
            {/if}
          </span>
        {/if}
      </div>
      <div class="bar-end">
        {#if me && filters}
          <div class="bar-filters">
            {#if platforms.length > 1}
              <div class="pick" role="group" aria-label="Filter by platform">
                <button type="button" aria-pressed={!platform} onclick={() => choose(days, undefined)} onkeydown={stepGroup}>All</button>
                {#each platforms as p (p)}
                  <button type="button" aria-pressed={platform === p} onclick={() => choose(days, p)} onkeydown={stepGroup}><Icon name={p} /><span>{PLATFORM[p]}</span></button>
                {/each}
              </div>
            {/if}
            <div class="bar-select">
              <Icon name="calendar" />
              <select aria-label="Date range" value={days} onchange={e => choose(Number(e.currentTarget.value), device)}>
                <option value={7}>Last 7 days</option>
                <option value={30}>Last 30 days</option>
                <option value={90}>Last 90 days</option>
              </select>
              <Icon name="down" />
            </div>
          </div>
          <span class="bar-sep bar-sep-chrome" aria-hidden="true"></span>
        {/if}
        <div class="theme-pick" role="radiogroup" aria-label="Theme">
          {#each themeOptions as t, i (t.value)}
            <button
              type="button"
              role="radio"
              aria-checked={theme.choice === t.value}
              aria-label={t.ariaLabel}
              title={t.hint}
              tabindex={theme.choice === t.value ? 0 : -1}
              onclick={() => setTheme(t.value)}
              onkeydown={e => stepTheme(e, i)}
            ><Icon name={t.icon} /></button>
          {/each}
        </div>
      </div>
    </header>
    <main id="main" tabindex="-1">
      {#if error}<div class="notice bad" role="alert"><Icon name="warn" /><p>{error}</p><button class="button" onclick={reload}>Try again</button></div>{/if}
      {#if me}
        {@const context = { me, apps, app, owner, reload, days, platform, platforms, query, to }}
        {#if chosen && !app}<div class="notice"><Icon name="warn" /><p>This app is gone, or you may not see it. These are all your apps.</p></div>{/if}
        <div class="head"><div><h1>{title}</h1>{#if lead}<p class="soft">{lead}</p>{/if}</div>{@render actions?.(context)}</div>
        <svelte:boundary>{@render children(context)}{#snippet failed()}<Blank icon="warn" title="This page has a fault" text="Your data is safe. Load the page again, and tell whoever looks after Dwell if it stays like this."><button class="button main" onclick={() => location.reload()}>Load again</button></Blank>{/snippet}</svelte:boundary>
      {:else if !error}<div class="skeleton" role="status"><span class="sr">Loading</span><i></i><i></i><i></i></div>{/if}
    </main>
  </div>
</div>
<div class="toast" role="status">{toast.text}</div>
