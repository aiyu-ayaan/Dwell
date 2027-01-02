<!-- The frame of every page after sign-in: menu, app switcher, account, and the bar with the choices. Pages get what everybody needs through `children`. -->
<script lang="ts" module>
  export type Context = {
    me: Me; /** Of the chosen mode: the live apps, or the development apps. */ apps: App[]; /** All of them. */ every: App[]; dev: boolean; app: App | undefined; owner: boolean; reload: () => Promise<void>;
    /** What is chosen at the top. `query` is the same for a request, for example "days=30&app=4". */
    days: number; platform: Platform | undefined; platforms: Platform[]; /** Only people who ever sent this value of a custom field. */ sent: Sent | undefined; query: string;
    /** An address in this app that keeps the choices. */
    to: (path: string, app?: number) => string;
  };
  /** From the page before, so the menu is there at once. */
  let kept: { me: Me; apps: App[] } | undefined;
</script>

<script lang="ts">
  import { onMount, tick, type Snippet } from 'svelte';
  import { api, Failed, message, type App, type Me, type Platform } from '../lib/api';
  import { live } from '../lib/live.svelte';
  import { DWELL_ICON, letterIcon } from '../lib/favicon';
  import { setTheme, theme, type ThemeChoice } from '../lib/theme.svelte';
  import { toast } from '../lib/toast.svelte';
  import { looksDev, number, PLATFORM, PLATFORMS } from '../lib/words';
  import Blank from './Blank.svelte';
  import FieldFilter, { type Sent } from './FieldFilter.svelte';
  import Icon, { type IconName } from './Icon.svelte';
  import Mark from './Mark.svelte';
  /** `filters`: this page is about days and devices. `group`: also about many people, so a custom field can choose them. `crumbs` stand before the title. */
  let { page, title, lead = '', filters = false, group = filters, crumbs = [], children, actions }: { page: string; title: string | ((app: App | undefined) => string); lead?: string; filters?: boolean; group?: boolean; crumbs?: { name: string; href: string }[]; children: Snippet<[Context]>; actions?: Snippet<[Context]> } = $props();

  type PopoverId = 'range' | 'theme';
  const GROUPS: { name: string; links: { id: IconName; name: string; href: string; /** What developers and other products call it. */ dev?: string }[] }[] = [
    { name: 'Understand', links: [{ id: 'overview', name: 'Overview', href: '/' }, { id: 'reports', name: 'Reports', href: '/reports/' }, { id: 'devices', name: 'Devices', href: '/devices/' }, { id: 'places', name: 'Places', href: '/places/' }, { id: 'people', name: 'People', href: '/people/' }] },
    { name: 'Act', links: [{ id: 'controls', name: 'Controls', href: '/controls/', dev: 'Remote config' }, { id: 'feedback', name: 'Feedback', href: '/feedback/' }] },
    { name: 'Set up', links: [{ id: 'settings', name: 'Settings', href: '/settings/' }] },
  ];
  // What belongs to one app keeps the chosen app in its address, so it can be shared.
  const SCOPED = GROUPS[0].links.concat(GROUPS[1].links).map(l => l.id as string);
  const RANGES: { days: number; label: string; short: string }[] = [
    { days: 7, label: 'Last 7 days', short: '7d' },
    { days: 30, label: 'Last 30 days', short: '30d' },
    { days: 90, label: 'Last 90 days', short: '90d' },
  ];
  const THEMES: { value: ThemeChoice; icon: IconName; label: string }[] = [
    { value: 'system', icon: 'auto', label: 'Auto' },
    { value: 'light', icon: 'sun', label: 'Light' },
    { value: 'dark', icon: 'moon', label: 'Dark' },
  ];
  let me = $state(kept?.me), apps = $state<App[]>(kept?.apps ?? []), error = $state(''), menu = $state(false), chosen = $state<number>(), days = $state(30), device = $state<Platform>(), only = $state.raw<Sent>(), askedDev = $state(false);
  let openMenu = $state<PopoverId | null>(null);
  let sideEl = $state<HTMLElement>(), switcher = $state<HTMLDetailsElement>(), account = $state<HTMLDetailsElement>(), opener = $state<HTMLButtonElement>(), closer = $state<HTMLButtonElement>();
  let rangeWrap = $state<HTMLDivElement>(), rangeBtn = $state<HTMLButtonElement>(), rangeMenu = $state<HTMLDivElement>();
  let themeWrap = $state<HTMLDivElement>(), themeBtn = $state<HTMLButtonElement>(), themeMenu = $state<HTMLDivElement>();
  let drawerReturnFocus: HTMLElement | null = null;
  const app = $derived(apps.find(a => a.id === chosen)), owner = $derived(me?.member.role === 'owner');
  // Only the address says it, so that test numbers are never shown to somebody who did not ask for them.
  const dev = $derived(app ? app.dev : askedDev), shown = $derived(apps.filter(a => a.dev === dev)), devApps = $derived(apps.filter(a => a.dev).length);
  // Made before there were development apps, or added without the choice. Only people who may change it are told.
  const misfiled = $derived(apps.filter(a => !a.dev && a.role !== 'viewer' && looksDev(a.name)).length);
  const allHref = (path: string, d = dev) => d ? `${path}?dev=true` : path;
  const news = $derived((app ? [app] : shown).reduce((n, a) => n + a.open_feedback, 0));
  const platforms = $derived(PLATFORMS.filter(p => (app ? [app] : shown).some(a => a.platforms.includes(p))));
  const platform = $derived(device && platforms.includes(device) ? device : undefined);
  /** The same in an address and in a request. */
  const asked = (s: Sent) => ({ sent: s.key, is: JSON.stringify(s.value) });
  // A custom field belongs to one app.
  const sent = $derived(app ? only : undefined);
  const query = $derived(`days=${days}${app ? `&app=${app.id}` : dev ? '&dev=true' : ''}${platform ? `&platform=${platform}` : ''}${sent ? `&${new URLSearchParams(asked(sent))}` : ''}`);
  const heading = $derived(typeof title === 'string' ? title : title(app));
  const here = $derived(SCOPED.includes(page) ? GROUPS.flatMap(g => g.links).find(l => l.id === page)!.href : '/');
  const activeRange = $derived(RANGES.find(r => r.days === days) ?? RANGES[1]);
  const activeTheme = $derived(THEMES.find(t => t.value === theme.choice) ?? THEMES[0]);
  const systemLabel = $derived(theme.system === 'dark' ? 'Dark' : 'Light');
  const activeThemeHint = $derived(theme.choice === 'system' ? `Theme: Auto (${systemLabel})` : `Theme: ${activeTheme.label}`);
  const context = $derived<Context | undefined>(me ? { me, apps: shown, every: apps, dev, app, owner, reload, days, platform, platforms, sent, query, to } : undefined);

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
  function triggerFor(id: PopoverId) { return id === 'range' ? rangeBtn : themeBtn; }
  function menuFor(id: PopoverId) { return id === 'range' ? rangeMenu : themeMenu; }
  function closePopover(restoreFocus = false) {
    const prev = openMenu;
    openMenu = null;
    if (restoreFocus && prev) triggerFor(prev)?.focus();
  }
  async function openPopover(id: PopoverId, focusAt?: 'checked' | 'first' | 'last') {
    openMenu = id;
    if (!focusAt) return;
    await tick();
    const items = Array.from(menuFor(id)?.querySelectorAll<HTMLButtonElement>('[role="menuitemradio"]') ?? []);
    if (!items.length) return;
    const target = focusAt === 'first' ? items[0]
      : focusAt === 'last' ? items[items.length - 1]
      : items.find(el => el.getAttribute('aria-checked') === 'true') ?? items[0];
    target?.focus();
  }
  function togglePopover(id: PopoverId) {
    if (openMenu === id) closePopover(false);
    else openPopover(id);
  }
  function onTriggerKey(e: KeyboardEvent, id: PopoverId) {
    if (e.key === 'ArrowDown') { e.preventDefault(); openPopover(id, 'first'); }
    else if (e.key === 'ArrowUp') { e.preventDefault(); openPopover(id, 'last'); }
    else if (e.key === 'Enter' || e.key === ' ') {
      e.preventDefault();
      if (openMenu === id) closePopover(true);
      else openPopover(id, 'checked');
    } else if (e.key === 'Escape' && openMenu === id) {
      e.preventDefault();
      closePopover(true);
    }
  }
  function onMenuKey(e: KeyboardEvent, i: number, count: number, id: PopoverId) {
    const k = e.key;
    if (k === 'Escape') { e.preventDefault(); closePopover(true); return; }
    if (k === 'Tab') { closePopover(false); return; }
    const next = k === 'ArrowDown' ? (i + 1) % count
      : k === 'ArrowUp' ? (i - 1 + count) % count
      : k === 'Home' ? 0 : k === 'End' ? count - 1 : -1;
    if (next < 0) return;
    e.preventDefault();
    const items = menuFor(id)?.querySelectorAll<HTMLButtonElement>('[role="menuitemradio"]');
    items?.[next]?.focus();
  }
  function pickRange(d: number) {
    choose(d, device);
    closePopover(true);
  }
  function pickTheme(choice: ThemeChoice) {
    setTheme(choice);
    closePopover(true);
  }
  function to(path: string, id = chosen): string {
    const q = new URLSearchParams();
    if (id) q.set('app', String(id)); else if (dev) q.set('dev', 'true'); if (days !== 30) q.set('days', String(days)); if (platform) q.set('platform', platform);
    if (only && id === chosen) for (const [k, v] of Object.entries(asked(only))) q.set(k, v);
    return q.size ? `${path}${path.includes('?') ? '&' : '?'}${q}` : path;
  }
  /** What else stands in the address stays, for example which person this page is about. */
  function choose(d: number, p: Platform | undefined) {
    days = d; device = p;
    const q = new URLSearchParams(location.search); for (const own of ['app', 'dev', 'days', 'platform', 'sent', 'is']) q.delete(own);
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
  function show(open: boolean) {
    if (open) {
      drawerReturnFocus = document.activeElement instanceof HTMLElement ? document.activeElement : (opener ?? null);
      menu = true;
      requestAnimationFrame(() => closer?.focus());
    } else {
      menu = false;
      const target = drawerReturnFocus?.isConnected ? drawerReturnFocus : opener;
      drawerReturnFocus = null;
      requestAnimationFrame(() => target?.focus());
    }
  }
  function onDrawerKey(e: KeyboardEvent) {
    if (!menu || e.key !== 'Tab' || !sideEl) return;
    const focusables = Array.from(
      sideEl.querySelectorAll<HTMLElement>('a[href], button:not([disabled]), summary, input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])')
    ).filter(el => el.offsetParent !== null);
    if (!focusables.length) return;
    const first = focusables[0], last = focusables[focusables.length - 1];
    if (e.shiftKey && document.activeElement === first) {
      e.preventDefault();
      last.focus();
    } else if (!e.shiftKey && document.activeElement === last) {
      e.preventDefault();
      first.focus();
    }
  }
  function read() {
    if (typeof location === 'undefined') return;
    const q = new URLSearchParams(location.search), d = Number(q.get('days')), p = q.get('platform') as Platform;
    chosen = q.get('app') ? Number(q.get('app')) : undefined;
    days = [7, 90].includes(d) ? d : 30;
    device = PLATFORMS.includes(p) ? p : undefined;
    askedDev = q.get('dev') === 'true';
    const key = q.get('sent');
    try { only = chosen && key ? { key, value: JSON.parse(q.get('is') ?? '') } : undefined; } catch { only = undefined; }
  }
  if (kept) read(); // before the page asks for its numbers
  $effect(() => {
    void page;
    read();
  });
  $effect(() => {
    const link = document.querySelector<HTMLLinkElement>('link[rel="icon"]');
    if (!link) return;
    if (!app) { link.href = DWELL_ICON; return; }
    const style = getComputedStyle(document.documentElement), value = (name: string) => style.getPropertyValue(name).trim();
    const letter = letterIcon(app.name, value(`--app${app.tone || 1}`), value('--on-colour'));
    link.href = letter;
    const address = app.icon;
    if (!address) return;
    // A picture that does not load leaves the letter.
    let old = false;
    const picture = new Image();
    picture.referrerPolicy = 'no-referrer';
    picture.onload = () => { if (!old) link.href = address; };
    picture.src = address;
    return () => { old = true; };
  });
  $effect(() => {
    if (!menu) return;
    const prev = document.body.style.overflow;
    document.body.style.overflow = 'hidden';
    return () => { document.body.style.overflow = prev; };
  });
  onMount(() => { read(); reload(); });
</script>

<!-- A page kept by the browser would still show everything after signing out. -->
<svelte:window onpageshow={e => { if (e.persisted) location.reload(); }}
  onpopstate={read}
  onclick={e => {
    const target = e.target as Node;
    for (const d of [switcher, account]) if (d && !d.contains(target)) d.open = false;
    if (openMenu === 'range' && rangeWrap && !rangeWrap.contains(target)) closePopover(false);
    if (openMenu === 'theme' && themeWrap && !themeWrap.contains(target)) closePopover(false);
    if (menu && sideEl?.contains(target) && (target as Element).closest('a[href]')) show(false);
  }}
  onkeydown={e => {
    if (e.key === 'Tab' && menu) { onDrawerKey(e); return; }
    if (e.key !== 'Escape') return;
    if (openMenu) { closePopover(true); return; }
    for (const d of [switcher, account]) if (d?.open) { d.open = false; d.querySelector('summary')?.focus(); return; }
    if (menu) show(false);
  }} />

<a class="skip" href="#main">Skip to content</a>
<div class="app">
  {#if menu}<button type="button" class="drawer-backdrop" aria-label="Close menu" tabindex="-1" onclick={() => show(false)}></button>{/if}
  <aside
    bind:this={sideEl}
    class={['side', menu && 'shown']}
    id="side"
    role={menu ? 'dialog' : undefined}
    aria-modal={menu ? 'true' : undefined}
    aria-label={menu ? 'Navigation menu' : undefined}
  >
    <button type="button" class="button menu" bind:this={closer} aria-label="Close menu" onclick={() => show(false)}><Icon name="close" /></button>
    {#if me}
      <details class="switch" bind:this={switcher}>
        <summary aria-label="App: {app?.name ?? 'All apps'}. Change app">
          {#if app}<Mark {app} />{:else}<span class="mark all" aria-hidden="true"><Icon name="apps" /></span>{/if}
          <span><strong>{app?.name ?? 'All apps'}</strong><small>{app ? said(app) : `${shown.length} ${dev ? 'development ' : ''}${shown.length === 1 ? 'app' : 'apps together'}`}</small></span>
          <Icon name="updown" />
        </summary>
        <div class="drop">
          <ul><li><a href={allHref(here)} aria-current={app ? undefined : 'true'}><span class="mark all" aria-hidden="true"><Icon name="apps" /></span><span><strong>{dev ? 'All development apps' : 'All apps'}</strong><small>{shown.length} together</small></span>{#if !app}<Icon name="check" />{/if}</a></li></ul>
          <ul>{#each shown as a (a.id)}<li><a href={to(here, a.id)} aria-current={a === app ? 'true' : undefined}><Mark app={a} /><span><strong>{a.name}</strong><small>{said(a)}</small></span>{#if a === app}<Icon name="check" />{/if}</a></li>{/each}</ul>
          {#if devApps || dev}<a class="add" href={allHref(here, !dev)}><Icon name={dev ? 'back' : 'devices'} />{dev ? 'Back to live apps' : `Development apps (${devApps})`}</a>{/if}
          {#if misfiled && !dev}<a class="add" href="/settings/"><Icon name="warn" /><span>Move {misfiled === 1 ? 'an app' : `${misfiled} apps`} to development<small>Named “dev”, but counted as live</small></span></a>{/if}
          {#if owner}<a class="add" href="/add/"><Icon name="plus" />Add app</a>{/if}
        </div>
      </details>
      <nav aria-label="Main">
        {#each GROUPS as group (group.name)}
          <h2 id="nav-{group.name}">{group.name}</h2>
          <ul aria-labelledby="nav-{group.name}">
            {#each group.links as l (l.id)}
              <li><a href={SCOPED.includes(l.id) ? to(l.href) : allHref(l.href)} aria-current={l.id === page ? 'page' : undefined}><Icon name={l.id} />{l.name}{#if l.dev}<small>{l.dev}</small>{/if}{#if l.id === 'feedback' && news}<span class="count">{news}<span class="sr"> new</span></span>{/if}</a></li>
            {/each}
          </ul>
        {/each}
      </nav>
      <details class="me" bind:this={account}>
        <summary aria-label="Your account: {me.member.name}"><span class="face" aria-hidden="true">{me.member.name.slice(0, 1).toUpperCase()}</span><span><strong>{me.member.name}</strong>{#if me.member.name !== me.member.email}<small>{me.member.email}</small>{/if}</span><Icon name="updown" /></summary>
        <div class="drop"><a class="add" href="/settings/account/">Your account</a><button class="add" onclick={leave}>Sign out</button></div>
      </details>
    {/if}
  </aside>
  <div>
    <header class="bar">
      <div class="bar-context">
        <button class="bar-icon-btn bar-menu-btn" type="button" bind:this={opener} aria-label="Open menu" aria-expanded={menu} aria-controls="side" onclick={() => show(true)}><Icon name="menu" /></button>
        <nav class="crumb" aria-label="Breadcrumb">
          {#if me}
            <ol>
              {#if SCOPED.includes(page)}<li><span>{app?.name ?? 'All apps'}</span><Icon name="next" /></li>{/if}
              {#each crumbs as c, i (i)}<li><a href={c.href === here ? to(c.href) : c.href}>{c.name}</a><Icon name="next" /></li>{/each}
              <li class="crumb-current"><strong aria-current="page">{heading}</strong></li>
            </ol>
          {/if}
        </nav>
        {#if me && dev}<span class="chip dev-mode">Development</span>{/if}
        {#if me && live.at}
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
          {#if platforms.length > 1}
            <div class="bar-tabs" role="group" aria-label="Filter by platform">
              <button type="button" class="bar-tab" data-platform="all" aria-pressed={!platform} onclick={() => choose(days, undefined)} onkeydown={stepGroup}><Icon name="all" /><span>All</span></button>
              {#each platforms as p (p)}
                <button type="button" class="bar-tab" data-platform={p} aria-pressed={platform === p} onclick={() => choose(days, p)} onkeydown={stepGroup}><Icon name={p} /><span>{PLATFORM[p]}</span></button>
              {/each}
            </div>
            <span class="bar-sep bar-sep-tabs" aria-hidden="true"></span>
          {/if}
          <div class="bar-pop bar-range" bind:this={rangeWrap}>
            <button
              type="button"
              class="bar-trigger"
              bind:this={rangeBtn}
              aria-haspopup="menu"
              aria-expanded={openMenu === 'range'}
              aria-controls="bar-range-menu"
              aria-label="Date range: {activeRange.label}"
              onclick={() => togglePopover('range')}
              onkeydown={e => onTriggerKey(e, 'range')}
            >
              <Icon name="calendar" />
              <span class="bar-trigger-label">{activeRange.label}</span>
              <Icon name="down" />
            </button>
            {#if openMenu === 'range'}
              <div class="bar-popover" id="bar-range-menu" role="menu" aria-label="Date range" bind:this={rangeMenu}>
                {#each RANGES as r, i (r.days)}
                  <button
                    type="button"
                    class="bar-option"
                    role="menuitemradio"
                    aria-checked={days === r.days}
                    onclick={() => pickRange(r.days)}
                    onkeydown={e => onMenuKey(e, i, RANGES.length, 'range')}
                  >
                    <span class="bar-option-main"><span class="bar-option-label">{r.label}</span></span>
                    <span class="bar-option-tag">{r.short}</span>
                    <span class="bar-option-check" aria-hidden="true">{#if days === r.days}<Icon name="check" />{/if}</span>
                  </button>
                {/each}
              </div>
            {/if}
          </div>
        {/if}
        <div class="bar-pop bar-theme" bind:this={themeWrap}>
          <button
            type="button"
            class="bar-icon-btn"
            bind:this={themeBtn}
            aria-haspopup="menu"
            aria-expanded={openMenu === 'theme'}
            aria-controls="bar-theme-menu"
            aria-label={activeThemeHint}
            title={activeThemeHint}
            onclick={() => togglePopover('theme')}
            onkeydown={e => onTriggerKey(e, 'theme')}
          ><Icon name={activeTheme.icon} /></button>
          {#if openMenu === 'theme'}
            <div class="bar-popover bar-popover-theme" id="bar-theme-menu" role="menu" aria-label="Theme" bind:this={themeMenu}>
              {#each THEMES as t, i (t.value)}
                <button
                  type="button"
                  class="bar-option"
                  role="menuitemradio"
                  aria-checked={theme.choice === t.value}
                  onclick={() => pickTheme(t.value)}
                  onkeydown={e => onMenuKey(e, i, THEMES.length, 'theme')}
                >
                  <Icon name={t.icon} />
                  <span class="bar-option-main">
                    <span class="bar-option-label">{t.label}</span>
                    {#if t.value === 'system'}<span class="bar-option-sub">System · {systemLabel}</span>{/if}
                  </span>
                  <span class="bar-option-check" aria-hidden="true">{#if theme.choice === t.value}<Icon name="check" />{/if}</span>
                </button>
              {/each}
            </div>
          {/if}
        </div>
      </div>
    </header>
    <main id="main" tabindex="-1">
      {#if error}<div class="notice bad" role="alert"><Icon name="warn" /><p>{error}</p><button type="button" class="button" onclick={reload}>Try again</button></div>{/if}
      {#if context}
        {#if chosen && !app}<div class="notice"><Icon name="warn" /><p>This app is gone, or you may not see it. These are all your apps.</p></div>{/if}
        <div class="head"><div><h1>{heading}</h1>{#if lead}<p class="soft">{lead}</p>{/if}</div>{@render actions?.(context)}{#if group && app}<FieldFilter {app} {sent} choose={s => { only = s; choose(days, device); }} />{/if}</div>
        <svelte:boundary onerror={e => console.error(e)}>{@render children(context)}{#snippet failed()}<Blank icon="warn" title="This page has a fault" text="Your data is safe. Load the page again, and tell whoever looks after Dwell if it stays like this."><button type="button" class="button main" onclick={() => location.reload()}>Load again</button></Blank>{/snippet}</svelte:boundary>
      {:else if !error}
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
          </div>
          <div class="skel-card" aria-hidden="true">
            <span class="skel-bar skel-w-md"></span>
            <span class="skel-bar skel-w-full"></span>
            <span class="skel-bar skel-w-lg"></span>
          </div>
        </div>
      {/if}
    </main>
  </div>
</div>
<div class="toast" role="status">{toast.text}</div>
