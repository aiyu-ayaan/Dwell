<script lang="ts">
  import { onMount } from 'svelte';
  import { api, Failed, message, type App, type Me } from '../lib/api';
  const NAMES: Record<string, string> = { web: 'Web', desktop: 'Desktop', android: 'Android' };
  const ROLES = { viewer: 'You can look', editor: 'You can change it', owner: 'You are an owner' };
  let me = $state<Me>(), apps = $state<App[]>([]), error = $state('');

  async function load() {
    error = '';
    // The session can end while the page is open. The server guards the page itself.
    try { [me, apps] = await Promise.all([api<Me>('GET', '/me'), api<App[]>('GET', '/apps')]); } catch (e) { if (e instanceof Failed && e.status === 401) location.replace('/sign-in/'); else error = message(e); }
  }
  async function leave() {
    try { await api('POST', '/sign-out'); location.replace('/sign-in/'); } catch (e) { error = message(e); }
  }
  onMount(load);
</script>

<!-- A page kept by the browser would still show everything after signing out. -->
<svelte:window onpageshow={e => { if (e.persisted) location.reload(); }} />
<header class="top"><div class="brand"><span class="lanes" aria-hidden="true"><i></i><i></i><i></i></span>Dwell</div><button class="button" onclick={leave}>Sign out</button></header>
<main class="home">
  {#if error}<p class="bad" role="alert">{error}</p><button class="button" onclick={load}>Try again</button>{/if}
  {#if me}
    <div><h1>Your apps</h1><p class="soft">Signed in as {me.member.name}{me.member.name === me.member.email ? '' : `, ${me.member.email}`}</p></div>
    <section class="card" aria-label="Apps">
      {#if apps.length}<ul>{#each apps as app (app.id)}<li><span><strong>{app.name}</strong><br /><span class="soft">{app.platforms.map(p => NAMES[p] ?? p).join(', ')}</span></span><span class="soft">{ROLES[app.role]}</span></li>{/each}</ul>
      {:else}<p class="soft">There is no app here yet.</p>{/if}
    </section>
    <p class="soft">Reports, controls, feedback and the other screens are not built yet.</p>
  {:else if !error}<p class="soft" role="status">Loading</p>{/if}
</main>
