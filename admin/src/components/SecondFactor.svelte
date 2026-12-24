<!-- Two-step sign-in in the own account: a code from an authenticator app after the password. -->
<script lang="ts">
  import { tick } from 'svelte';
  import { api, message, type FactorSetup, type Me } from '../lib/api';
  import { copy, note } from '../lib/toast.svelte';
  import CodeInput from './CodeInput.svelte';
  import Icon from './Icon.svelte';
  import Secret from './Secret.svelte';
  let { me, reload }: { me: Me; reload: () => Promise<void> } = $props();
  type Doing = 'on' | 'codes' | 'off';
  const PATH = '/me/second-factor', YES: Record<Doing, string> = { on: 'Switch on', codes: 'Make new codes', off: 'Switch off' };
  let doing = $state<Doing>(), setup = $state<FactorSetup>(), codes = $state<string[]>([]), password = $state(''), code = $state(''), error = $state(''), busy = $state(false), card: HTMLElement;

  /** The card is low on the page, so the new part also has to be brought into view. */
  function look(at: string) { const found = card.querySelector<HTMLElement>(at); found?.scrollIntoView({ block: 'center' }); found?.focus({ preventScroll: true }); }
  async function open(what: Doing) {
    busy = true; error = password = code = '';
    try { if (what === 'on') setup = await api<FactorSetup>('POST', PATH); codes = []; doing = what; } catch (e) { error = message(e); }
    busy = false; await tick();
    if (doing) look(what === 'on' ? 'h3' : '#factor-password');
  }
  async function close() { doing = setup = undefined; error = password = code = ''; await tick(); look(codes.length ? 'h3' : 'button'); }
  async function submit(e: SubmitEvent) {
    e.preventDefault(); busy = true; error = '';
    const what = doing!, proof = { password, code };
    try {
      if (what === 'off') await api('DELETE', PATH, proof);
      else codes = (await api<{ recovery_codes: string[] }>(what === 'on' ? 'PUT' : 'POST', what === 'on' ? PATH : `${PATH}/recovery-codes`, proof)).recovery_codes;
      await reload(); await close();
      note({ on: 'Two-step sign-in is on. You are signed out everywhere else', codes: 'New codes made. The old ones do not work any more', off: 'Two-step sign-in is off' }[what]);
    } catch (e) { error = message(e); }
    busy = false;
  }
</script>

<section class="card" bind:this={card!}>
  <header class="line"><div><h2>Two-step sign-in</h2><p class="soft">After your password, Dwell asks for a code from an app on your phone.</p></div>
    <span class={['with', me.second_factor ? 'good' : 'soft']}><Icon name={me.second_factor ? 'check' : 'off'} />{me.second_factor ? 'On' : 'Off'}</span></header>
  {#if codes.length}
    <h3 tabindex="-1">Save your recovery codes</h3>
    <p>Without your phone, each of them lets you in once. Keep them where you keep important papers or in a password manager. They are shown only now.</p>
    <ol class="codes">{#each codes as c (c)}<li><code>{c}</code></li>{/each}</ol>
    <div class="actions"><button type="button" class="button main" onclick={() => copy(codes.join('\n'))}>Copy the codes</button><button type="button" class="button" onclick={() => { codes = []; close(); }}>I have saved them</button></div>
  {:else if doing}
    {#if doing === 'on' && setup}
      <h3 tabindex="-1">Add Dwell to your app</h3>
      <p>Scan the picture with an authenticator app, for example Google Authenticator, Microsoft Authenticator or your password manager.</p>
      <svg class="qr" viewBox="-4 -4 {setup.qr.size + 8} {setup.qr.size + 8}" role="img" aria-label="QR code for the authenticator app. The key below holds the same"><path d={setup.qr.path} /></svg>
      <Secret label="Or type this key into the app" value={setup.secret} />
      <p><a href={setup.link}>Open the app on this device</a></p>
    {:else if doing === 'off'}<p>From then on your password alone is enough to sign in. Your recovery codes stop working.</p>
    {:else}<p>You get ten new recovery codes. The old ones stop working.</p>{/if}
    <form method="post" onsubmit={submit}>
      <input class="sr" type="text" value={me.member.email} autocomplete="username" readonly tabindex="-1" aria-hidden="true" />
      <div class="field"><label for="factor-password">Your password</label><input id="factor-password" type="password" bind:value={password} required autocomplete="current-password" aria-invalid={!!error || undefined} aria-describedby={error ? 'factor-error' : undefined} /></div>
      <CodeInput id="factor-code" bind:value={code} errorId={error ? 'factor-error' : ''} recovery={doing !== 'on'} />
      <p id="factor-error" class="bad" role="alert" hidden={!error}>{error}</p>
      <div class="actions"><button class={['button', doing === 'off' ? 'danger' : 'main']} disabled={busy}>{busy ? 'Working' : YES[doing]}</button><button type="button" class="button" disabled={busy} onclick={close}>Cancel</button></div>
    </form>
  {:else}
    {#if me.second_factor}<p class={{ bad: me.recovery_codes < 3 }}>{me.recovery_codes === 1 ? '1 recovery code is' : `${me.recovery_codes || 'No'} recovery codes are`} left.{me.recovery_codes < 3 ? ' Make new ones before you need them.' : ''}</p>{/if}
    {#if error}<p class="bad" role="alert">{error}</p>{/if}
    <div class="actions">{#if me.second_factor}<button type="button" class="button" onclick={() => open('codes')}>New recovery codes</button><button type="button" class="button danger" onclick={() => open('off')}>Switch off</button>
      {:else}<button type="button" class="button main" disabled={busy} onclick={() => open('on')}>Set up</button>{/if}</div>
  {/if}
</section>
