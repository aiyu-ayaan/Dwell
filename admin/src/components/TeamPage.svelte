<script lang="ts">
  import { onMount } from 'svelte';
  import { api, message, type Access, type Member, type TeamMember } from '../lib/api';
  import { ROLE, when } from '../lib/words';
  import { note } from '../lib/toast.svelte';
  import type { Context } from './Shell.svelte';
  import AccessInput from './AccessInput.svelte';
  import Confirm from './Confirm.svelte';
  import Secret from './Secret.svelte';
  let { me, every: apps, owner, reload }: Context = $props();
  type Invite = Access & { id: number; email: string; expires_at: string };
  let team = $state<{ members: TeamMember[]; invites: Invite[] }>(), error = $state(''), confirm: Confirm;
  let email = $state(''), name = $state(''), access = $state<Access>({ role: 'viewer', apps: {} }), way = $state<'password' | 'link'>('password'), problem = $state(''), busy = $state(false);
  let made = $state<{ title: string; text: string; label: string; value: string }>();
  let dialog = $state<HTMLDialogElement>(), editing = $state<Member>(), changed = $state<Access>({ role: null, apps: {} });

  // Below a role for everything, the smaller ones for single apps would only confuse.
  const clean = (a: Access): Access => ({ role: a.role, apps: a.role === 'owner' || a.role === 'editor' ? {} : a.apps });
  const say = (a: Access) => [a.role && (a.role === 'owner' ? 'Owner' : `${ROLE[a.role]}, all apps`), ...Object.entries(a.apps).map(([id, r]) => `${ROLE[r]}: ${apps.find(x => x.id === Number(id))?.name ?? 'a deleted app'}`)].filter(Boolean).join('. ') || 'No access';
  async function load() { if (!owner) { error = 'Only owners can see the team.'; return; } try { team = await api('GET', '/team'); error = ''; } catch (e) { error = message(e); } }
  onMount(load);
  async function add(e: SubmitEvent) {
    e.preventDefault(); busy = true; problem = '';
    try {
      if (way === 'password') { const r = await api<{ password: string }>('POST', '/team', { email, name, ...clean(access) }); made = { title: `${name || email} can sign in now`, text: 'Pass on this password. It is shown only once, and the person has to choose their own at the first sign-in.', label: `Password for ${email}`, value: r.password }; }
      else { const r = await api<{ link: string }>('POST', '/team/invites', { email, ...clean(access) }); made = { title: `${email} is invited`, text: 'Pass on this link. It is shown only once, and works once within 7 days.', label: 'Invite link', value: r.link }; }
      email = name = ''; access = { role: 'viewer', apps: {} }; await load();
    } catch (e) { problem = message(e); }
    busy = false;
  }
  function edit(m: Member) { editing = m; changed = { role: m.role, apps: { ...m.apps } }; problem = ''; dialog?.showModal(); }
  async function save(e: SubmitEvent) {
    e.preventDefault(); busy = true; problem = '';
    try { await api('PUT', `/team/${editing!.id}`, clean(changed)); dialog?.close(); note('Saved. It counts at once'); await Promise.all([load(), reload()]); } catch (e) { problem = message(e); }
    busy = false;
  }
  const link = (m: Member) => confirm.show({ title: `New way in for ${m.name}?`, text: 'You get a link to pass on, for somebody who cannot sign in any more. When it is used, they are signed out everywhere else. Two-step sign-in stays on.', yes: 'Make a link', act: async () => { const r = await api<{ link: string }>('POST', `/team/${m.id}/new-link`); made = { title: `New link for ${m.name}`, text: 'It is shown only once, and works once within 7 days.', label: 'Link', value: r.link }; scrollTo({ top: 0 }); } });
  const reset = (m: Member) => confirm.show({ title: `Reset two-step sign-in for ${m.name}?`, text: `For somebody who lost the phone and the recovery codes. First make sure that it is really ${m.name} who asks. They are signed out everywhere, and then the password alone is enough until they set it up again.`, yes: 'Reset', act: async () => { await api('DELETE', `/team/${m.id}/second-factor`); await load(); note('Two-step sign-in reset'); } });
  const remove = (m: Member) => confirm.show({ title: `Remove ${m.name}`, type: m.email, text: `${m.name} loses access to Dwell:`, lost: ['Signed out at once, on every device', 'Password and connected logins are deleted. To come back, they need a new invite', 'What they changed stays, and the change log says “somebody who left”'], yes: 'Remove this person', act: async () => { await api('DELETE', `/team/${m.id}`); if (m.id === me.member.id) location.replace('/sign-in/'); else await load(); } });
  const cancel = async (i: Invite) => { try { await api('DELETE', `/team/invites/${i.id}`); await load(); note('Invite cancelled'); } catch (e) { error = message(e); } };
</script>

{#if error}<p class="bad" role="alert">{error}</p>{/if}
{#if made}<section class="card made" role="status"><header class="line"><h2>{made.title}</h2><button type="button" class="button" onclick={() => (made = undefined)}>I have passed it on</button></header><p>{made.text}</p><Secret label={made.label} value={made.value} /></section>{/if}
{#if team}
  <section class="card"><header><h2>People</h2></header>
    <ul class="rows">{#each team.members as m (m.id)}<li class="line"><div><strong>{m.name}</strong>{#if m.id === me.member.id}<span class="soft"> (you)</span>{/if}<br /><span class="soft">{m.name === m.email ? '' : `${m.email}. `}{say(m)}{m.must_change_password ? '. Has not signed in yet' : ''}{m.second_factor ? '. Two-step sign-in' : ''}</span></div>
      <div class="actions"><button type="button" class="button" onclick={() => edit(m)}>Change access</button><button type="button" class="button" onclick={() => link(m)}>New link</button>{#if m.second_factor && m.id !== me.member.id}<button type="button" class="button" onclick={() => reset(m)}>Reset two-step sign-in</button>{/if}<button type="button" class="button danger" onclick={() => remove(m)}>Remove</button></div></li>{/each}
      {#each team.invites as i (i.id)}<li class="line"><div><strong>{i.email}</strong><br /><span class="soft">Invited until {when(i.expires_at)}. {say(i)}</span></div><div class="actions"><button type="button" class="button" onclick={() => cancel(i)}>Cancel invite</button></div></li>{/each}</ul></section>
  <section class="card"><header><h2>Add a person</h2></header>
    <form method="post" onsubmit={add}>
      <div class="field"><label for="add-email">Email address</label><input id="add-email" type="email" bind:value={email} required autocomplete="off" aria-invalid={(!!problem && !dialog?.open) || undefined} aria-describedby={problem && !dialog?.open ? 'team-add-error' : undefined} /></div>
      <AccessInput id="add" bind:value={access} {apps} />
      <fieldset class="field"><legend>How do they get in?</legend>
        <label class="choice"><input type="radio" value="password" bind:group={way} /><span><strong>With a password Dwell makes</strong><small>They choose their own at the first sign-in.</small></span></label>
        <label class="choice"><input type="radio" value="link" bind:group={way} /><span><strong>With an invite link</strong><small>They choose a password or a login service.</small></span></label></fieldset>
      {#if way === 'password'}<div class="field"><label for="add-name">Name</label><input id="add-name" bind:value={name} maxlength="100" autocomplete="off" /></div>{/if}
      <p id="team-add-error" class="bad" role="alert" hidden={!problem || !!dialog?.open}>{problem}</p>
      <div><button class="button main" disabled={busy}>{way === 'password' ? 'Add person' : 'Make invite link'}</button></div>
    </form></section>
{/if}
<dialog bind:this={dialog} aria-labelledby="edit-title"><form method="post" onsubmit={save}><h2 id="edit-title">What may {editing?.name} do?</h2><AccessInput id="edit" bind:value={changed} {apps} /><p class="bad" role="alert" hidden={!problem}>{problem}</p><div class="actions"><button type="button" class="button" onclick={() => dialog?.close()}>Cancel</button><button class="button main" disabled={busy}>Save</button></div></form></dialog>
<Confirm bind:this={confirm!} />
