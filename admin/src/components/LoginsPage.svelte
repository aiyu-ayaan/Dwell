<script lang="ts">
  import { onMount } from 'svelte';
  import { api, message, type Provider } from '../lib/api';
  import { note } from '../lib/toast.svelte';
  import type { Context } from './Shell.svelte';
  import Confirm from './Confirm.svelte';
  import Secret from './Secret.svelte';
  let { owner }: Context = $props();
  const KINDS: Record<string, { name: string; where: string }> = {
    google: { name: 'Google', where: 'In the Google Cloud console, make an OAuth client for a web application.' },
    microsoft: { name: 'Microsoft', where: 'In the Entra admin center, make an app registration.' },
    slack: { name: 'Slack', where: 'At api.slack.com/apps, make an app with the scopes openid, email and profile.' },
    github: { name: 'GitHub', where: 'In GitHub under Settings, Developer settings, make an OAuth app.' },
    oidc: { name: 'Another one, for example Okta or Keycloak', where: 'The service has to speak OpenID Connect and take its secret in the body (client_secret_post).' },
  };
  let list = $state<Provider[]>(), error = $state(''), confirm: Confirm;
  let kind = $state('google'), name = $state(''), issuer = $state(''), tenant = $state(''), clientId = $state(''), secret = $state(''), problem = $state(''), busy = $state(false), callback = $state('');
  let dialog = $state<HTMLDialogElement>(), renewing = $state<Provider>(), fresh = $state('');

  async function load() { try { list = await api('GET', '/sign-in'); error = ''; } catch (e) { error = message(e); } }
  onMount(load);
  async function add(e: SubmitEvent) {
    e.preventDefault(); busy = true; problem = '';
    try {
      const made = await api<{ callback: string }>('POST', '/providers', { kind, client_id: clientId, client_secret: secret, ...(name && { name }), ...(issuer && (kind === 'oidc' || kind === 'github') && { issuer }), ...(tenant && kind === 'microsoft' && { tenant }) });
      callback = made.callback; name = issuer = tenant = clientId = secret = ''; await load();
    } catch (e) { problem = message(e); }
    busy = false;
  }
  function renew(p: Provider) { renewing = p; fresh = ''; problem = ''; dialog?.showModal(); }
  async function save(e: SubmitEvent) { e.preventDefault(); busy = true; problem = ''; try { await api('PUT', `/providers/${renewing!.id}`, { client_secret: fresh }); dialog?.close(); note('Secret replaced'); } catch (e) { problem = message(e); } busy = false; }
  const remove = (p: Provider) => confirm.show({ title: `Remove ${p.name}`, type: p.name, text: `Nobody can sign in with ${p.name} any more:`, lost: ['Everybody is disconnected from it. To use it again, each person has to connect again', 'Whoever has no password needs a new link from you', 'The client ID and the secret are deleted'], yes: 'Remove this service', act: async () => { await api('DELETE', `/providers/${p.id}`); await load(); } });
</script>

{#if error}<p class="bad" role="alert">{error}</p>{/if}
{#if !owner}<p class="soft">Only owners can change login services.</p>{:else}
  {#if callback}<section class="card made" role="status"><header class="line"><h2>One more step</h2><button type="button" class="button" onclick={() => (callback = '')}>Done</button></header><p>Enter this callback address in the settings of the service. Without it nobody can sign in with it.</p><Secret label="Callback address" value={callback} /></section>{/if}
  {#if list?.length}<section class="card"><header><h2>In use</h2><p class="soft">A login alone gives no access. A person connects it with an invite link or under <a href="/settings/account/">Your account</a>.</p></header>
    <ul class="rows">{#each list as p (p.id)}<li class="line"><strong>{p.name}</strong><div class="actions"><button type="button" class="button" onclick={() => renew(p)}>Replace secret</button><button type="button" class="button danger" onclick={() => remove(p)}>Remove</button></div></li>{/each}</ul></section>{/if}
  <section class="card"><header><h2>Add a login service</h2></header>
    <form method="post" onsubmit={add}>
      <div class="field"><label for="kind">Service</label><select id="kind" bind:value={kind}>{#each Object.entries(KINDS) as [id, k] (id)}<option value={id}>{k.name}</option>{/each}</select><small>{KINDS[kind].where} It gives you a client ID and a secret.</small></div>
      {#if kind === 'oidc' || kind === 'github'}<div class="field"><label for="issuer">Address of the service</label><input id="issuer" type="url" bind:value={issuer} required={kind === 'oidc'} placeholder={kind === 'github' ? 'https://github.com' : 'https://login.example.com'} aria-invalid={(!!problem && !dialog?.open) || undefined} /></div>{/if}
      {#if kind === 'microsoft'}<div class="field"><label for="tenant">Tenant</label><input id="tenant" bind:value={tenant} aria-describedby="tenant-help" /><small id="tenant-help">Limits it to your company. Empty means any Microsoft account.</small></div>{/if}
      <div class="field"><label for="client">Client ID</label><input id="client" bind:value={clientId} required autocomplete="off" aria-invalid={(!!problem && !dialog?.open) || undefined} /></div>
      <div class="field"><label for="secret">Secret</label><input id="secret" type="password" bind:value={secret} required autocomplete="off" aria-invalid={(!!problem && !dialog?.open) || undefined} aria-describedby={problem && !dialog?.open ? 'secret-help login-add-error' : 'secret-help'} /><small id="secret-help">Stored encrypted and never shown again.</small></div>
      <div class="field"><label for="label">Name on the button</label><input id="label" bind:value={name} placeholder={kind === 'oidc' ? 'Company account' : KINDS[kind].name} maxlength="100" /></div>
      <p id="login-add-error" class="bad" role="alert" hidden={!problem || !!dialog?.open}>{problem}</p>
      <div><button class="button main" disabled={busy}>Add service</button></div>
    </form></section>
{/if}
<dialog bind:this={dialog} aria-labelledby="renew-title"><form method="post" onsubmit={save}><h2 id="renew-title">New secret for {renewing?.name}</h2><div class="field"><label for="fresh">Secret</label><input id="fresh" type="password" bind:value={fresh} required autocomplete="off" aria-invalid={!!problem || undefined} aria-describedby={problem ? 'renew-error' : undefined} /></div><p id="renew-error" class="bad" role="alert" hidden={!problem}>{problem}</p><div class="actions"><button type="button" class="button" onclick={() => dialog?.close()}>Cancel</button><button class="button main" disabled={busy}>Replace</button></div></form></dialog>
<Confirm bind:this={confirm!} />
