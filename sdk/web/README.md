# Dwell for the web, Electron and Tauri

MIT. TypeScript library for websites, the Electron main process, and pages in Electron or Tauri. It counts what people do, reads remote controls, and sends feedback to a Dwell server that your company hosts.

**Nothing is recorded before `setConsent(true)`.** Until somebody agrees, Overview and Reports stay empty for that person, and nothing is kept for later. Without `login` in the options, call `identify` again after the consent if somebody is signed in, because before it did nothing. Controls and feedback work without consent.

```sh
pnpm add dwell-sdk@alpha    # plain "dwell-sdk" can give an older alpha
```

No other packages are needed. It is made of ES modules with types.

| Import | For |
| --- | --- |
| `dwell-sdk` | Websites |
| `dwell-sdk/node` | The Electron main process |
| `dwell-sdk/bridge` | Pages in Electron and Tauri |
| `dwell-sdk/feedback` | The feedback dialog. Loaded only if you import it |
| `dwell-sdk/firebase` | `login` for Firebase Authentication |

## Start

```ts
import { createDwell } from 'dwell-sdk';

export const dwell = createDwell({ url: 'https://dwell.example.com', appKey: 'app_...', version: '2.1.0' });
```

Or with the `dwell-services.json` that the admin app gives for your app:

```ts
import file from './dwell-services.json'; // TypeScript needs "resolveJsonModule": true

export const dwell = createDwell({ ...file, version: '2.1.0' });
```

- Call it once, early. It never throws and never waits for the network. Your app works the same when Dwell cannot be reached.
- `url` needs `https`. `http` works only for `localhost`, `127.0.0.1` and `10.0.2.2`.
- The app key is public. It can only send.
- `version` has at most 50 letters. The rest is cut off, and without one an empty text is sent.
- If a browser keeps nothing, for example because the person blocks all site data, everything works from memory until the page is left.
- On a server that renders pages it does nothing, so it can be in shared code.

## Consent

```ts
dwell.setConsent(true);                              // remembered on this device and sent to Dwell
dwell.setConsent(false);                             // stops, and deletes what still waits on the device
```

**Call it only when the person answers, not at each start.** When somebody said no on another device, the library stops recording here too, and `status().refusedElsewhere` is true. A `true` after that is a new yes, and it counts.

What was already sent stays on the server.

## Events

```ts
dwell.track('document_exported', { format: 'pdf', pages: 12 });
```

- A name has 1 to 100 letters. The properties are one object of at most 8 KB, at most 20 levels deep, best with text, numbers, and true or false. Anything else is not kept and counts as `invalid`.
- Never send names, email addresses or passwords. Page addresses can hold secrets, so page views are not recorded by themselves.
- The library itself sends `app_opened`, `app_active` (every 4 minutes while somebody is there), `app_closed` and `events_dropped`. They make the number of visits and the typical time right. Coming back within 10 seconds, or from another tab of the same website, is not opening it again.

**Update the Dwell server before the app.** A server without `/v1/consent` answers this library's choice about consent with an error. The choice goes first, so everything else waits until the server is updated.

## Sign-in and sign-out

Tell the library how to find out who is signed in, and call neither `identify` nor `reset`:

```ts
const dwell = createDwell({
  url, appKey, version,
  login: {
    token: async fresh => user ? await user.token(fresh) : null,   // null: nobody. undefined: not known yet
    onChange: changed => auth.listen(changed),                     // without it, a change is noticed within 5 minutes
  },
});
```

A function alone, `login: fresh => …`, works too. With Firebase Authentication:

```ts
import { firebaseLogin } from 'dwell-sdk/firebase';

const dwell = createDwell({ url, appKey, version, login: firebaseLogin(getAuth(app)) });
```

The server must know the login service: set it in the settings of the app. An anonymous Firebase user is linked like anybody else.

Without `login`:

```ts
dwell.identify(token);   // after a sign-in, and at each start if you like
dwell.reset();           // at sign-out
```

Your backend makes the token: a JWT with HS256, signed with the key for sign-ins of the app, with `sub` (your own ID of the person as text, never an email address) and `exp`. [example/serve.ts](example/serve.ts) shows it in a few lines. A person who does this on each device counts once.

## Controls

```ts
const dwell = createDwell({
  url, appKey, version,
  controls: { defaults: { upload_limit_mb: 20, pdf_export: true }, details: { plan: 'pro' } },
});

dwell.config.wholeNumber('upload_limit_mb');       // at once, always a value
dwell.config.bool('new_editor', false);            // or with a default in the call, which comes first
```

| Setting | Meaning | Starts as |
| --- | --- | --- |
| `defaults` | Values built into the app | `{}` |
| `refreshSeconds` | How often to ask while somebody uses the app. At least 60, or 10 with `debug` | 900 |
| `timeoutSeconds` | For one request, 1 to 30 | 10 |
| `apply` | `next_start`: new values wait for the next page load, start or `apply()`. `at_once`: they count when they arrive | `next_start` |
| `details` | What the app knows, for lines of controls: text, numbers, true and false, up to 100. Change them later with `dwell.setDetails({ … })`, which replaces all of them | `{}` |
| `debug` | Allows the shorter interval | `false` |

| Function of `dwell.config` | Gives |
| --- | --- |
| `bool`, `text`, `number`, `wholeNumber`, `json` | The value from the server, else the default in the call, else the one in `defaults`, else `false`, `''`, `0` or `null`. A value of another type counts as missing |
| `all()` | Everything that counts now |
| `source(key)` | `server`, `default` or `none` |
| `refresh()` | Asks now, at most once in 10 seconds: `changed`, `same`, `waiting` or `failed` |
| `apply()` | Newly arrived values count now. `true` if one changed |
| `onChange(keys => …)` | Told when new values start to count. Gives a function that stops it |
| `info()` | `lastAnswer`, `problem`, and `waiting`: new values wait for `apply()` |

Values are public. Never put a secret there.

## Feedback

```ts
import { openFeedback } from 'dwell-sdk/feedback';

button.addEventListener('click', () => openFeedback(dwell));
```

It gives a function that closes the dialog. With your own form, call `dwell.feedback('problem', null, 'The export stops at page 12.')`. It says at once whether that is valid. Spaces around the text are taken off.

| Option | Meaning | Starts as |
| --- | --- | --- |
| `kinds` | Which of `problem`, `idea`, `rating`, `other`, and their order. One alone is not shown as a choice | problem, idea, rating |
| `kind` | Chosen at first | The first of `kinds` |
| `score` | 1 to 5 for kinds other than a rating: `hidden` or `optional`. With `optional`, a button takes the number back | `hidden` |
| `message` | The text of a rating: `optional` or `hidden` | `optional` |
| `texts` | Any of the words, for example `{ title: 'Rückmeldung', send: 'Senden' }`. Your editor lists all of them. `lettersLeft` and `lettersOver` need `{count}` | English |
| `onSent`, `onClose` | Told what happened. `onSent` gets the kind, score and message | |

**Look.** It follows the `color-scheme` of your page. Without one, a page is light, and so is the dialog. The text has the size that the person chose in the browser. Nothing else of your page's style comes in, so set the font with the variable.

```css
dwell-feedback {
  color-scheme: light dark;            /* only if your page does not say it */
  --dwell-accent: #0b5d4e;             /* main button and what is chosen */
  --dwell-on-accent: #fff;
  --dwell-radius: 4px;
  --dwell-font: 'Mona Sans', sans-serif;
}
dwell-feedback::part(send) { min-width: 10rem; }
```

- Variables: `--dwell-ink`, `-soft`, `-panel`, `-line`, `-hover`, `-accent`, `-on-accent`, `-bad`, `-focus`, `-radius`, `-font`. For different colours in light and dark, use `light-dark(…, …)`.
- Parts: `dialog`, `header`, `title`, `close`, `form`, `kinds`, `score`, `choice`, `clear`, `label`, `field`, `hint`, `count`, `error`, `send`, `sent`.

If a style of your page hides the dialog all the same, it closes at once and the console says why, because it would block the page.

A text that was not sent is still there when the dialog opens again on the same page.

### Your own design

Draw the form yourself with `render`, with a close button of your own. Your element keeps your page's styles, and you draw the panel behind it too: give your element a background. The dialog still opens and closes, holds the focus, and keeps what was not sent. `form.send()` checks and sends: an empty list means it is on its way, otherwise it names what is wrong (`score`, `message`, `long`, `failed`).

```ts
openFeedback(dwell, {
  kinds: ['idea', 'problem'],
  render(form, close) {
    const box = document.createElement('div');
    box.className = 'my-feedback'; // your styles
    box.innerHTML = '<textarea aria-label="Your feedback"></textarea><button type="button">Send</button><p role="alert"></p>';
    const [text, button, problem] = [box.querySelector('textarea')!, box.querySelector('button')!, box.querySelector('p')!];
    text.value = form.message;
    text.addEventListener('input', () => form.setMessage(text.value));
    button.addEventListener('click', () => {
      const wrong = form.send();
      if (wrong.length) problem.textContent = 'Write a few words first.';
      else close();
    });
    return box;
  },
});
```

Without any dialog, `feedbackForm(dwell, options)` gives the same `form` for a place of your own. Kinds, numbers and texts are in `form.kinds`, `form.kind`, `form.setKind()`, `form.score`, `form.setScore()`, `form.hasScore` and `form.lettersLeft`.

## Electron

The main process owns the client, so all windows are one install. Pages use the bridge. [example/electron](example/electron) is a complete app.

```ts
// main process, after app.whenReady()
import { createDwell } from 'dwell-sdk/node';

const dwell = createDwell({ folder: join(app.getPath('userData'), 'dwell'), url, appKey, version: app.getVersion(), language: app.getLocale() });
ipcMain.handle('dwell', (event, method, args) => dwell.call(method, args));   // check event.senderFrame, see the example
app.on('browser-window-focus', () => dwell.setInUse(true));
app.on('browser-window-blur', () => dwell.setInUse(false));
```

```ts
// preload
contextBridge.exposeInMainWorld('dwellCall', (method: string, args: unknown[]) => ipcRenderer.invoke('dwell', method, args));

// page
import { connectDwell } from 'dwell-sdk/bridge';
const dwell = await connectDwell(window.dwellCall);   // the same functions as above, also for openFeedback
```

- Without `setInUse` the visit time is wrong, because a library cannot see windows. The report about lost events (`events_dropped`) also waits until the app is in use.
- One process owns the folder. A second one works from memory, but its `setConsent(false)` counts for all of them, and what waited before it is deleted, also when a yes follows at once. If the owner has already noticed the no, only a yes in the owner starts it again. A no is on the disk when the call returns.
- `http` to the own computer never goes through a proxy. `https` uses `fetch` of Node and what is set for it.
- Before the app ends, wait for `dwell.close()`. It takes 2 seconds at most. What does not arrive waits for the next start.
- It needs `zlib.crc32` of Node (22.2 or newer).

## Tauri

The Rust library owns the client. Its `call` answers the same messages, for example from one command:

```ts
import { invoke } from '@tauri-apps/api/core';
import { connectDwell } from 'dwell-sdk/bridge';

const dwell = await connectDwell((method, args) => invoke('dwell', { method, args }));
```

When people sign in on the page and not in Rust or the main process, give the login to the page: `connectDwell(call, login)`.

Behind the bridge, values that change with `at_once` are noticed within a minute.

## Status

`await dwell.status()` is for a page that only your team sees. `dwell.flush()` sends now, unless the server asked for a pause.

| Field | Meaning |
| --- | --- |
| `consent` | Whether anything is recorded |
| `refusedElsewhere` | The person said no on another device |
| `needsToken` | The token of the login was too old, and a fresh one is asked for |
| `waiting`, `messages` | Events, and choices about consent, links and feedback, that wait on the device |
| `dropped` | Lost since the last report: `full`, `refused`, `invalid` |
| `lastSent` | Milliseconds since 1970, or `null` |
| `problem` | What is wrong now, in words, or `null`. It goes away when the same thing works again |
| `saved` | `false` if the storage cannot be used, or another process owns the folder. Then everything works from memory until the end |

## What is kept where

| | Website | Electron |
| --- | --- | --- |
| Waiting events, links, feedback | IndexedDB `dwell`, up to 5 MB of events | `dwell.log` in your folder, up to 50 MB of events |
| Install, visitor, session, consent, last values of controls | localStorage, names that start with `dwell.` | The same file |

- When the queue is full, the oldest events go, are counted, and are reported. Links and feedback are never removed.
- All tabs share everything, and one tab sends at a time. Two different Dwell apps on one website would share one queue, which does not work yet.
- An event leaves the device only after a receipt from Dwell. Sending twice counts once.
- A website that nobody opens again sends nothing. Browsers can delete stored data, Safari after 7 days of use without a visit.
- A damaged line in `dwell.log` is left out and counts as `invalid`. The others stay.
- Nothing is encrypted on the device.

## Content-Security-Policy

`connect-src` needs the address of Dwell. Nothing else has to be opened: the dialog works with `style-src 'self'` and `script-src 'self'`. A browser without constructable style sheets (Safari before 16.4) falls back to a style element, which such a policy blocks. The dialog then works without its look.

## Example and tests

```sh
pnpm example     # website on http://localhost:4400 and a stand-in for Dwell on port 4401
pnpm test        # needs Node 26, looks at the types too; the tests in a real browser are skipped without Chrome
PICTURES=/tmp/pictures pnpm test   # also keeps pictures of the dialog, in a folder that exists
pnpm check
```

With a real Dwell, open `http://localhost:4400/example/website/?url=http://127.0.0.1:18080&key=app_...`. For the Electron example, start `pnpm example` first and then `pnpm install && pnpm start` in `example/electron`.
