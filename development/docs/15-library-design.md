# Design of the client libraries

Status: on 2026-12-22 this became the design that the Rust, TypeScript and Kotlin libraries are built from. It makes [07-client-libraries.md](07-client-libraries.md) exact and wins where the two disagree. The requests and answers are in the [contract](../../contract/README.md). Every library runs the cases in [contract/cases.json](../../contract/cases.json). Points marked "proposed" are choices the owner has not confirmed.

## Functions

Names follow the habit of each language (`set_consent`, `setConsent`). Nothing throws, blocks the interface or needs the network.

| Function | Does |
| --- | --- |
| `start(url, app_key, version, …)` | Reads the saved state and starts. Always gives a working object. If the storage cannot be used, it works from memory and `status` says so |
| `set_consent(analytics)` | Remembered. Before the first `true` no event is kept or sent. `false` deletes waiting events and links |
| `track(name, props)` | Checks, gives ID and time, saves, returns |
| `identify(token)` | Links the visitor to the person in the token |
| `reset()` | At sign-out: new visitor, new session, install stays |
| `feedback(kind, score, message)` | Saves it for sending. Says at once whether it is valid. There is also a [ready dialog](#feedback-dialog) |
| `config` | Reads values and has its own [settings and functions](#controls) |
| `set_details(details)` | What the app knows, for lines of controls. Not stored |
| `status()` | Waiting events, dropped events by reason, last successful send, last problem |
| `flush()` | Sends now, unless a wait that the server asked for is running |
| `close()` | A short last attempt, where the platform has an end |

`identify` takes only the token. The person's ID is its `sub`, so a second argument could only contradict it.

## Identities

- **Install, visitor, session:** random UUIDs, version 4. `event_id` and `batch` are version 7. They are kept apart from the key, so a new key in an app update keeps install and queue.
- **Session:** ends after 30 minutes without use, also across a restart of the app. The check is made when the next event is recorded.
- **Before consent** the install ID exists, because controls with a share need it. Events, visitor and session do not leave the device.
- **`identify`** reads `sub` from the token without checking the signature; the server checks it.
  - The visitor is already linked to the same `sub`: nothing is sent. An app can call it at each start.
  - The visitor belongs to another `sub`: a new visitor and session start first, as in `reset`.
  - Without consent it does nothing. The app calls it again after consent.
  - The link is remembered as done only after the server's answer.
- **409:** if the visitor in the link is still the current one, a new visitor starts and the link is sent again with it. If not, the link is dropped. A second 409 for the same link drops it.
- **403:** the link is dropped and `status` says that a new token is needed. Since 2026-12-25 the answer also says why (`expired`, `refused`, `off`, `deleted`, see the [contract](../../contract/README.md#say-who-signed-in)). `expired` is `fresh` below, and after `deleted` the library does not try this person again (#25).

### Following the app's own login (#25)

Written on 2026-12-25, for all three libraries. The app says once, at `start`, how to find out who is signed in. After that it calls neither `identify` nor `reset`.

`login` has two parts:

- **`token(fresh)`** answers without blocking the interface. `fresh` asks for a new token instead of a saved one. There are three answers: a token, **nobody**, or **unknown** (not ready yet, offline, an error, or no answer within 10 seconds). Each language tells nobody and unknown apart in its own way, and unknown never signs anybody out.
- **`on_change`** (optional) gets a function to call when the login changed. Without it a change is noticed later, and until then events belong to the person before.

When the library asks: at the start, when the app comes to the front, after `set_consent(true)`, when `on_change` says so, and every 5 minutes while in use. One question at a time. Without consent it never asks.

What follows is in the cases under `logins`. `before` is the `sub` the present visitor has or waits to get. The token is read without checking the signature, as in `identify`.

| `do` | Meaning |
| --- | --- |
| `nothing` | No request, no change |
| `link` | As `identify` |
| `new_visitor` | As `reset` |
| `new_visitor_and_link` | As `reset`, then `identify` |

Somebody the server refused has used the visitor too. So the next person gets a new one, although nobody was linked.

- **`fresh`** in `identify_answers`: with `login`, ask once with `fresh` and send that token for the same visitor, if it is for the same `sub`. If that is refused as expired too, or without `login`, it is a `drop`.
- **After a `drop`** the library does not send this `sub` again until the app said nobody or somebody else, or the app starts again. After the word `deleted` a new start is not enough: that is remembered with the state. Otherwise a deleted person would come back only because a device was still signed in.
- With `login`, calls to `identify` and `reset` do nothing and `status` says so. Without it they work as before.
- Tokens are never logged and never in `status`.
- **One owner.** In Electron and Tauri the process that owns the IDs follows the login. The login itself often lives in the page, so the page can hand its `login` to the owner over the bridge that exists. If several windows do that, the last answer that is not unknown counts.
- **Firebase** says nobody for a moment at each start, before it has read its own storage. That must be unknown. So its adapter waits until it is ready.

### Consent and deletion, in all three libraries

The server part is described in the [contract](../../contract/README.md#say-what-somebody-allows). What the libraries do:

- `set_consent` also puts the choice into the list of links and feedback, with the time of the choice. Only the last choice for a purpose has to wait there. It is sent before links and events, also after a no, when nothing else may be sent. `do` in the cases (`consent_answers`) says what follows.
- The same answer again is not sent twice. An app may call `set_consent` at each start, and that must not undo a no from another device.
- `visitor` is sent only if the server has confirmed the link of the present visitor. A no while a link still waits is therefore sent without it, and the link is deleted with the no. The no then belongs to the device.
- A no from elsewhere (`refused_purposes`, `refused_visitors`) acts like `set_consent(false)` on the device, but is not sent. `status` says that it came from another device, so the app can ask again.
- The login is still asked after a no from elsewhere, as long as the device itself has a yes. Otherwise nobody would notice that another person signs in. Nothing about it is sent.
- A no from elsewhere stays until the next `set_consent(true)` here, or until another person signs in: before `reset`, the choice was that of the person who left. What the device itself had said counts again after `reset`.
- `deleted_visitors` with the present visitor: a new visitor and session start, as in `reset`. No sign-in is sent again by itself.
- A library must not start recording because a list is empty or missing. Only a yes on this device does that.
- A token from a question for a saved one never replaces an expired one. Only a fresh one does.
- A server without `/v1/consent` holds back everything behind the choice, so the server is updated before the app.

## Events the library sends itself

Reports count time between events that are at most 5 minutes apart. Without a sign of life, reading for 10 minutes would count as nothing. Proposed names:

| Event | When |
| --- | --- |
| `app_opened` | The app comes to the front, or the start of a session |
| `app_active` | Every 4 minutes while in use, if nothing else was recorded in that time |
| `app_closed` | The app leaves the front |
| `events_dropped` | After a receipt, if events were lost since the last report. Properties `full`, `refused`, `invalid`: numbers |

"In use" is: web, the page is visible and there was input in the last 5 minutes; Android, an activity is started; Rust, what the app says with `set_in_use(bool)`, because a library cannot see windows. A page or activity change within an app is not a new `app_opened`.

- Somebody who was in front less than 10 seconds ago in the same session, for example in another tab or on the page before, adds no `app_opened`.
- If `track` already started the session, the app coming to the front right after it adds no second `app_opened`.
- `app_closed` is left out when the session has already ended. On a website it marks each page or tab that is left, so one visit can have several. They only mark time.
- The first input after a session has ended, on a page that stayed open, starts a new session with `app_opened`.
- `events_dropped` waits until the app is in use again, so that it never makes a visit that did not happen.

## Queue

- An event is saved before it is sent, and deleted only after a receipt that names its batch. No other answer deletes events.
- Largest size: web 5 MB, desktop 50 MB, Android 10 MB. If it is full, the oldest events go and are counted as `full`.
- Links and feedback wait in a list of their own. They are never removed to make room, and are sent first.
- Dropped counts are saved, so they survive a restart. They return to zero when `events_dropped` is recorded. An `events_dropped` that is itself lost is not counted.
- An event that the server would refuse (`events` in the cases) is not saved, and counts as `invalid`. So does one whose properties are nested more than 20 levels: the server refuses the whole batch with it, for ever.
- A damaged record is skipped and counted. It never takes the ones behind it along.
- **A no is a file of its own.** `set_consent(false)` creates it before it returns, apart from the work of the queue. Every process of the app looks at it, so a no wins everywhere, also when the state cannot be saved. A later yes leaves a trace of the no, so that what waited before it is deleted. A request already on its way cannot be called back.
- A damaged stretch in a file ends the trust in later notes about what was sent. Events go again, and repeats count once.
- **Rust and Android:** `track` gives the event to the thread that writes and does not wait for the disk. A program that is killed in the same moment can lose its last events.
- **Age.** The library does not delete by age. The server refuses events over 90 days and the library counts them. A device clock that is wrong for one hour could otherwise delete everything.
- The first problem with storage must not lose the running app: the library goes on in memory.

## Sending

- When: 20 events wait, or 30 seconds after the first, or the app leaves the front, or `flush`.
- A batch holds at most 500 events and 900 KB. After a receipt the next batch follows at once, until nothing waits.
- One request at a time, 30 seconds each at most. No redirects are followed.
- `url` must be `https`, or `http` to the own computer (`localhost`, `127.0.0.1`, `10.0.2.2` for the Android emulator). Otherwise nothing is sent and `status` says why. Requests with `http` use no proxy, so that nothing leaves the computer unencrypted.
- An answer is read up to 1 MB.

| `do` in the cases | Meaning |
| --- | --- |
| `delete` | Done. Remove from the device. The next request may follow |
| `drop` | Will never be valid. Remove and tell `status` |
| `split` | Try again with half the events. With a single event: `back_off` |
| `wait` | Keep. Not before `seconds`, and at most half as long again, at random. At most a day in the header, plus that random part |
| `back_off` | Keep. After failure number n wait at random between half and all of `min(10 × 2^(n-1), 3600)` seconds |
| `save`, `keep` | Config only: replace the saved values and `ETag` as one, or leave them |

- One wait covers links, feedback and events, because it is the same server. Controls have a wait of their own.
- A success sets the failures to zero. `back_off` ends early when the network returns or the app comes to the front. `wait` does not end early.
- The web library keeps the wait across page loads. Otherwise every click on a website would ask a server that is down. A new key or address ends the old wait.

## Time

The server finds the right time from the age `sent_at - ts`. That is wrong if the device clock changed while the event waited. So the library also keeps, with each event, a clock that only counts forward and the ID of its run (a page load, a process, or a start of the phone).

- Events of the current run: `sent_at = ts + (forward clock now - forward clock then)`. This is the present time on the clock that the event was recorded with.
- Events of an earlier run: `sent_at` is the device clock.
- Only events for which `sent_at` agrees within 1 second, or that all come from earlier runs, go into one batch. `ts` never changes.
- These two values stay on the device.
- The forward clock must also count while the computer sleeps. Linux: `CLOCK_BOOTTIME`, Apple: `CLOCK_MONOTONIC`, Android: `elapsedRealtime`, Node: the time since the computer started. The clock of a browser can stand still, so there a jump of the device clock of up to 7 days forward counts as sleep, and a longer one as a corrected clock.

## Controls

- Reads come from the saved values, else from the built-in value. A value of another type gives the built-in one.
- Asks at the start, on the interval while in use, when the app comes to the front after more than the interval, and after `set_details` changed something.
- An answer is saved whole with its `ETag`.

The app chooses these settings at `start`. Each has a value that fits most apps.

| Setting | Meaning | Starts as |
| --- | --- | --- |
| `defaults` | The values built into the app, in one place. A read uses the default given in the call first, then this one. The admin app can export the file | Empty |
| `refresh_seconds` | How often to ask while in use. At least 60, or 10 with `debug` | 900 |
| `timeout_seconds` | For one request for controls, 1 to 30 | 10 |
| `apply` | `next_start`: new values wait for the next start or `apply()`. `at_once`: they count as soon as they arrive | `next_start` |
| `details` | What the app knows about itself, for lines of controls | Empty |

| Function of `config` | Does |
| --- | --- |
| `bool`, `text`, `number`, `whole_number`, `json` | Reads one value |
| `all()` | The values that count now, over `defaults` |
| `source(key)` | `server`, `default` or `none`, for a debug screen |
| `refresh()` | Asks now, at most once in 10 seconds, and never during a wait that the server asked for. Gives `changed`, `same`, `waiting` or `failed`, and never throws |
| `apply()` | See above. Says whether a value changed |
| `on_change(listener)` | Told which keys changed, when new values start to count. Gives a way to stop listening |
| `info()` | Last answer, last problem, whether new values wait for `apply()` |

- Consent is not needed: the request stores nothing on the server.

## Feedback dialog

An app can also draw the whole form itself (26.12.2026): `DwellFeedbackContainer` on Android, and `openFeedback(dwell, { render })` or `feedbackForm()` on the web. The library keeps the draft, checks, sends and, with the dialog, holds the focus.

## dwell-services.json and proof of the Android build (26.12.2026, not released)

- Android `Dwell.start(context)` reads `assets/dwell-services.json`; Rust `Config::from_file`; web `createDwell({ ...file, version })`.
- The Android library attests only when Dwell answers with `x-dwell-challenge`, on its network thread. Events wait on the device until a pass is given.

The function `feedback` stays, for apps that draw their own form. Beside it there is a ready dialog that an app can change. It uses only the public functions, so it is an optional part and costs nothing when it is not included.

| Library | Dialog |
| --- | --- |
| Android | Composable `DwellFeedbackDialog` in its own module `dwell-feedback`, so `dwell` itself needs no Compose |
| Web, Electron, Tauri | `openFeedback(dwell, options)` in `dwell-sdk/feedback`: a native `<dialog>` in a shadow root, so page styles and dialog styles do not mix |
| Rust | None, because there is no common toolkit. A Tauri app uses the web dialog through the bridge |

What the app can choose:

| Option | Meaning | Starts as |
| --- | --- | --- |
| `kinds` | Which of problem, idea, rating, other are offered, and their order. With one kind there is no choice to make, so it is not shown | problem, idea, rating |
| `kind` | The one selected at first | The first of `kinds` |
| `score` | For kinds other than rating: `hidden` or `optional`. A rating always needs it | `hidden` |
| `message` | For a rating: `optional` or `hidden`. The others always need it | `optional` |
| `texts` | Every word in the dialog, for other languages | English |
| Look | Android: the app's `MaterialTheme`, a `modifier`, and slots for header, footer and the score. Web: CSS variables, light and dark, and `::part` | Follows the app or system |
| `on_sent`, `on_close` | Told what happened | Nothing |

- After sending, the dialog says thank you and that the text is on its way, not that it has arrived. It also works offline.
- "Send" explains what is missing instead of being dead without a reason. The number of letters left shows from 4,500 of 5,000.
- A text that is not sent yet survives turning the phone, and closing by accident within the same page or screen.
- It works by keyboard and screen reader, focus returns to where it was, targets are at least 48 dp or 44 px, and motion follows the system setting.
- It asks for no name or email address, and says that personal details should not be written.
- Opening it records nothing. A rating never leads to a Google Play review.

## What Overview and Reports get

| Number in the admin app | Comes from |
| --- | --- |
| People, new people, coming back | `visitor`, on every event. Kept across restarts, new only after `reset` |
| Visits | `session`, by the rule of 30 minutes |
| Typical time | Times of events in one session with gaps of at most 5 minutes, so `app_active` fills quiet use and `app_closed` marks the end |
| Versions | `version`, as it was when the event happened |
| Platforms | `platform` of the batch |
| Signed-in share, one person on several devices | `identify` |
| What people do | `track`, and `app_opened`. `app_active`, `app_closed` and `events_dropped` are not something people did, so lists of what people do leave them out |
| Lost events | `events_dropped`. Reports say how many events devices had to throw away |

- `app_opened` is recorded before the first `track` of a session, also when the app calls `track` straight after the start. When `track` causes it, its time is 1 millisecond before that event. With the same time, Reports would see no order between the two, and nobody would get from the first step to the second.
- Time in the background is not usage: no event is sent by the library itself after `app_closed` until the app returns. An app that calls `track` in the background is still recorded.
- Each library has a test with a known day of use, with an exact number of sessions and events and exact times. After that day has gone through a local Dwell, Overview must show the same numbers as a count by hand.

## Several windows and webviews

- **Web:** all tabs share install, visitor, session and queue. One tab sends, chosen with Web Locks. Where they are missing, each tab may send; repeats count once.
- **Rust:** one process owns the folder, by a lock on a file. A second process works from memory with the same install, and `status` says so.
- **Electron:** the main process owns everything. **Tauri:** the Rust side does. Pages use the bridge of the web library, which forwards each call, so there is one install.
- **Bridge messages** are `(method, arguments)`, with the method names of the TypeScript library. The Rust library answers them in `call`. An unknown method or wrong argument gives an error value, never a crash.

## Platform facts that changed the plan

- `sendBeacon` cannot send the header `x-app-key`. The web library uses `fetch` with `keepalive`, which has the same limit of 64 KiB for all open requests ([MDN](https://developer.mozilla.org/en-US/docs/Web/API/RequestInit)). The last batch is cut to 60 KB.
- Android: identities, queue and values are excluded from backup by living in `noBackupFilesDir`, which the system never backs up ([Android](https://developer.android.com/reference/android/content/Context#getNoBackupFilesDir())).
- Android 17: an app with `targetSdk` 37 cannot reach a Dwell on the local network without the permission `ACCESS_LOCAL_NETWORK`. Requests time out. A Dwell on the internet is not affected.

## Examples

Each library has a small app that runs and uses the real library, not pieces of code in a document. They are built with the tests, so they cannot become wrong unnoticed.

| Folder | Shows |
| --- | --- |
| `sdk/rust/examples/` | A desktop program |
| `sdk/web/example/` | A website, and the main process and page of an Electron app |
| `sdk/android/example/` | An Android app with Compose |

Each one shows, in this order: start; **asking for consent**, with what happens on yes, no and a changed mind; events; sign-in with `identify`, called again after a later consent; sign-out; controls with their settings; feedback, with the ready dialog where there is one; status.

Until somebody agrees, nothing is recorded, and Overview and Reports stay empty for that person. The examples and each README say this first, because it looks like a mistake otherwise.

## Not in the first version

Surveys with questions made in the admin app, the inbox and push, and the live connection: the server has no request for them yet. Page views are not recorded by themselves, because addresses of pages can hold secrets; the app calls `track`.

## Device details on feedback (30.12.2026)

The libraries fill `system`, `system_version`, `device` and `language` on every piece of feedback. All four are optional in the request. Rust sends no device model.
