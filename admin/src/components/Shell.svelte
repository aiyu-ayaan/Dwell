<!-- The frame of every page after sign-in: menu, app switcher, account. Pages get what everybody needs through `children`. -->
<script lang="ts" module>
  export type Context = { me: Me; apps: App[]; app: App | undefined; owner: boolean; reload: () => Promise<void> };
</script>

<script lang="ts">
  import { onMount, type Snippet } from 'svelte';
  import { api, Failed, message, type App, type Me } from '../lib/api';
  import { toast } from '../lib/toast.svelte';
  import Icon, { type IconName } from './Icon.svelte';
  let { page, title, lead = '', children, actions }: { page: string; title: string; lead?: string; children: Snippet<[Context]>; actions?: Snippet<[Context]> } = $props();

  const GROUPS: { name: string; owner?: boolean; links: { id: IconName; name: string; href: string; owner?: boolean }[] }[] = [
    { name: 'Understand', links: [{ id: 'overview', name: 'Overview', href: '/' }, { id: 'reports', name: 'Reports', href: '/reports/' }] },
    { name: 'Act', links: [{ id: 'controls', name: 'Controls', href: '/controls/' }, { id: 'feedback', name: 'Feedback', href: '/feedback/' }] },
    { name: 'Set up', links: [{ id: 'apps', name: 'Apps', href: '/apps/' }, { id: 'team', name: 'Team', href: '/team/', owner: true }, { id: 'logins', name: 'Login services', href: '/logins/', owner: true }, { id: 'changes', name: 'Changes', href: '/changes/', owner: true }] },
  ];
  // What belongs to one app keeps the chosen app in its address, so it can be shared.
  const SCOPED = ['overview', 'reports', 'controls', 'feedback'];
  let me = $state<Me>(), apps = $state<App[]>([]), error = $state(''), menu = $state(false), chosen = $state<number>();
  let switcher = $state<HTMLDetailsElement>(), account = $state<HTMLDetailsElement>();
  const app = $derived(apps.find(a => a.id === chosen)), owner = $derived(me?.member.role === 'owner');
  const news = $derived((app ? [app] : apps).reduce((n, a) => n + a.open_feedback, 0));
  const scoped = $derived(SCOPED.includes(page));
  const to = (href: string, id = chosen) => id === undefined ? href : `${href}?app=${id}`;

  async function reload() {
    try { [me, apps] = await Promise.all([api<Me>('GET', '/me'), api<App[]>('GET', '/apps')]); error = ''; }
    catch (e) { if (e instanceof Failed && e.status === 401) location.replace('/sign-in/'); else error = message(e); }
  }
  async function leave() {
    try { await api('POST', '/sign-out'); location.replace('/sign-in/'); } catch (e) { error = message(e); }
  }
  onMount(() => { const id = new URLSearchParams(location.search).get('app'); if (id) chosen = Number(id); reload(); });
</script>

<!-- A page kept by the browser would still show everything after signing out. -->
<svelte:window onpageshow={e => { if (e.persisted) location.reload(); }}
  onclick={e => { for (const d of [switcher, account]) if (d && !d.contains(e.target as Node)) d.open = false; }}
  onkeydown={e => { if (e.key !== 'Escape') return; menu = false; for (const d of [switcher, account]) if (d?.open) { d.open = false; d.querySelector('summary')?.focus(); } }} />

<a class="skip" href="#main">Skip to content</a>
<div class="app">
  <aside class="side" class:shown={menu}>
    <button class="button menu" aria-label="Close menu" onclick={() => (menu = false)}><Icon name="close" /></button>
    {#if me}
      <details class="switch" bind:this={switcher}>
        <summary aria-label="App: {app?.name ?? 'All apps'}. Change app">
          <span class="mark" class:all={!app} aria-hidden="true">{#if app}{app.name[0]}{:else}<Icon name="apps" />{/if}</span>
          <span><strong>{app?.name ?? 'All apps'}</strong><small>{app ? app.platforms.map(p => ({ web: 'Web', desktop: 'Desktop', android: 'Android' })[p]).join(', ') : `${apps.length} ${apps.length === 1 ? 'app' : 'apps'}`}</small></span>
          <Icon name="updown" />
        </summary>
        <div class="drop">
          <ul>
            <li><a href={scoped ? location.pathname : '/'} aria-current={app ? undefined : 'true'}><span class="mark all" aria-hidden="true"><Icon name="apps" /></span>All apps</a></li>
            {#each apps as a (a.id)}<li><a href={to(scoped ? location.pathname : '/', a.id)} aria-current={a === app ? 'true' : undefined}><span class="mark" aria-hidden="true">{a.name[0]}</span>{a.name}</a></li>{/each}
          </ul>
          {#if owner}<a class="add" href="/apps/#new"><Icon name="plus" />Add app</a>{/if}
        </div>
      </details>
      <nav aria-label="Main">
        {#each GROUPS as group (group.name)}
          <h2 id="nav-{group.name}">{group.name}</h2>
          <ul aria-labelledby="nav-{group.name}">
            {#each group.links.filter(l => owner || !l.owner) as l (l.id)}
              <li><a href={to(l.href)} aria-current={l.id === page ? 'page' : undefined}><Icon name={l.id} />{l.name}{#if l.id === 'feedback' && news}<span class="count">{news}<span class="sr"> new</span></span>{/if}</a></li>
            {/each}
          </ul>
        {/each}
      </nav>
      <details class="me" bind:this={account}>
        <summary aria-label="Your account: {me.member.name}"><span class="face" aria-hidden="true">{me.member.name.slice(0, 1).toUpperCase()}</span><span><strong>{me.member.name}</strong><small>{me.member.email}</small></span><Icon name="updown" /></summary>
        <div class="drop"><a class="add" href="/account/">Your account</a><button class="add" onclick={leave}>Sign out</button></div>
      </details>
    {/if}
  </aside>
  <main id="main" tabindex="-1">
    <button class="button menu" aria-label="Open menu" aria-expanded={menu} onclick={() => (menu = true)}><Icon name="menu" />Menu</button>
    {#if error}<div class="notice bad" role="alert"><p>{error}</p><button class="button" onclick={reload}>Try again</button></div>{/if}
    {#if me}
      {@const context = { me, apps, app, owner, reload }}
      <div class="head"><div><h1>{title}</h1>{#if lead}<p class="soft">{lead}</p>{/if}</div>{@render actions?.(context)}</div>
      {#key chosen}{@render children(context)}{/key}
    {:else if !error}<p class="soft" role="status">Loading</p>{/if}
  </main>
</div>
<div class="toast" role="status">{toast.text}</div>
