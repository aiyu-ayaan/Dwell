<script lang="ts">
  import { onMount } from 'svelte';
  import { api, Failed, message, type App, type Platform } from '../lib/api';
  import { GUIDE, startCode } from '../lib/code';
  import { loginCode } from '../lib/login';
  import { download } from '../lib/csv';
  import { copy } from '../lib/toast.svelte';
  import { PLATFORM } from '../lib/words';
  import AndroidBuilds from './AndroidBuilds.svelte';
  import Icon from './Icon.svelte';
  import Plat from './Plat.svelte';
  import Secret from './Secret.svelte';
  let { app, reload }: { app: App; reload: () => Promise<void> } = $props();
  // null: the app has no key, so there is no file.
  let file = $state<{ app: string; url: string; appKey: string } | null>(), error = $state('');
  const key = $derived(file?.appKey), json = $derived(JSON.stringify(file, null, 2));
  onMount(() => {
    api<NonNullable<typeof file>>('GET', `/apps/${app.id}/connect-file`).then(f => (file = f), e => { if (e instanceof Failed && e.status === 404) file = null; else error = message(e); });
    const t = setInterval(() => { if (!document.hidden && app.connected.length < app.platforms.length) reload(); }, 5000);
    return () => clearInterval(t);
  });
  const guide = (p: Platform) => `https://github.com/aiyu-ayaan/Dwell/blob/master/sdk/${GUIDE[p]}/README.md`;
  const code = $derived(app.platforms.map(p => `// ${PLATFORM[p]}. How to add the library, and everything else it does: ${guide(p)}\n${startCode(p)}`).join('\n\n'));
  // One person on several devices counts once. An app without a sign-in needs nothing.
  const signIn = $derived(app.login ? loginCode(app.login) : `// Only if people sign in to ${app.name}. Then one person on several devices counts once.
// With Firebase, Auth0, Keycloak or a similar service: choose it at ${location.origin}/settings/app/?id=${app.id}#sign-in. The app gives Dwell its ID token, and your server needs no change.
// With your own server: make a key there. The instructions stand beside it.`);
  // For systems without a library. See contract/README.md.
  const requests = $derived(`# Numbers: a group of things people did. Delete them on the device only when the answer names the same "batch".
curl ${location.origin}/v1/batch -H 'x-app-key: ${key}' -H 'content-type: application/json' -d '{
  "batch": "<new UUID>", "sent_at": <now, milliseconds>, "install": "<UUID of this device>", "platform": "${app.platforms[0]}",
  "events": [{ "event_id": "<new UUID>", "ts": <when it happened, milliseconds>, "visitor": "<UUID of this person>", "session": "<UUID of this visit>",
               "name": "document_exported", "version": "1.0.0", "props": { "format": "pdf" } }] }'

# Controls: the answer is {"values": {...}}. Keep the last one, and start without waiting for a new one.
curl ${location.origin}/v1/config -H 'x-app-key: ${key}' -H 'content-type: application/json' -d '{ "install": "<UUID of this device>", "platform": "${app.platforms[0]}", "version": "1.0.0" }'

# Feedback: "kind" is problem, idea, rating (with a "score" from 1 to 5) or other.
curl ${location.origin}/v1/feedback -H 'x-app-key: ${key}' -H 'content-type: application/json' -d '{ "id": "<new UUID>", "install": "<UUID of this device>", "platform": "${app.platforms[0]}", "version": "1.0.0", "kind": "idea", "score": null, "message": "..." }'`);
  const letter = $derived(`Hi! Please connect ${app.name} to Dwell, our own tool for numbers, feedback and controls.

Save this as dwell-services.json in the app (I can also send the file):
${json}

"platform" is one of: ${app.platforms.join(', ')}

${code}

${signIn}

Nothing is recorded until the person agrees and the app says so. Until then the reports stay empty.
The libraries also have controls, sign-in and a feedback form. They keep everything on the device while Dwell cannot be reached.
The key is public. It can send data, never read it. Without a library, the app sends the requests itself: https://github.com/aiyu-ayaan/Dwell/blob/master/contract/README.md`);
</script>

{#if error}<p class="bad" role="alert">{error}</p>{:else if file === null}<div class="notice"><Icon name="warn" /><p>{app.name} has no key, so it cannot send anything.</p><a class="button" href="/settings/app/?id={app.id}">Make a key</a></div>
{:else if file}<ol class="steps narrow">
  <li><div><h2>Download the file for {app.name}</h2><p class="soft">dwell-services.json tells the app where your Dwell is and which app it is. Everything in it is public.</p><div class="actions"><button type="button" class="button main" onclick={() => download('dwell-services.json', json, 'application/json')}>Download dwell-services.json</button></div></div></li>
  <li><div><h2>Send it to your developer with the instructions</h2><p class="soft">The message has the file and the code for {app.platforms.map(p => PLATFORM[p]).join(', ')}.</p><div class="actions"><button type="button" class="button" onclick={() => copy(letter)}>Copy the message</button></div>
    <details><summary>I am the developer, show me the code</summary><Secret label="dwell-services.json" value={json} /><!-- svelte-ignore a11y_no_noninteractive_tabindex --><pre tabindex="0">{code}

{signIn}</pre><p class="soft small">The libraries are not in the public package lists yet. Each guide says how to add them. For other systems, send the requests yourself:</p><!-- svelte-ignore a11y_no_noninteractive_tabindex --><pre tabindex="0">{requests}</pre></details></div></li>
  {#if app.platforms.includes('android')}<li><div><h2>Say which Android builds are yours</h2><p class="soft">You can skip this. It stops others from sending as your Android app.</p><AndroidBuilds {app} /></div></li>{/if}
  <li><div><h2>Open the app once</h2><p class="soft">After your developer is done, open {app.name} yourself. This page then changes by itself.</p>
    <ul class="rows" aria-live="polite">{#each app.platforms as p (p)}<li class="line"><Plat on={p} />{#if app.connected.includes(p)}<span class="with good"><Icon name="check" />Connected</span>{:else}<span class="with soft"><Icon name="off" />Not connected yet</span>{/if}</li>{/each}</ul></div></li>
  <li><div><h2>Meanwhile, prepare its controls</h2><p class="soft">Decide what you want to switch on or off later.</p><div class="actions"><a class="button" href="/controls/?app={app.id}">Open controls</a><a class="button" href="/?app={app.id}">Open the overview</a></div></div></li>
</ol>{/if}
