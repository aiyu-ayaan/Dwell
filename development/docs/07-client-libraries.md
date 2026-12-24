# Client libraries and offline delivery

Status: proposed on 2026-12-21. The exact design that the libraries are built from is [15-library-design.md](15-library-design.md), and it wins where the two disagree. Sources were read on 2026-12-21. Points and numbers without a link are design choices to test.

This document is written from the side of the app that includes a Dwell library.

## Promises to the app

1. **Dwell never breaks the app.** A library does not throw, does not block the interface, and starts without the network.
2. **When Dwell is down, data waits on the device** and is sent when Dwell is back.
3. **Sending twice counts once.**
4. **Loss is never silent.** If something must be thrown away, the library counts it and reports the number.

**What no library can promise.** Data that is still on the device is gone when the user uninstalls the app, clears its storage, closes a private window, or loses the device. Safari also deletes a site's stored data after 7 days of Safari use without a visit to that site ([WebKit](https://webkit.org/blog/10218/full-third-party-cookie-blocking-and-more/)). So the honest promise is: an outage of Dwell loses nothing by itself.

## Use in an app

Kotlin:

```kotlin
Dwell.start(context, DwellConfig(url = "https://dwell.example.com", appKey = "app_..."))

Dwell.setConsent(analytics = true)
Dwell.track("document_exported", mapOf("format" to "pdf"))
Dwell.identify(signedToken)           // after sign-in
Dwell.reset()                         // at sign-out
val limit = Dwell.config.long("upload_limit_mb", default = 20)
```

TypeScript:

```ts
const dwell = createDwell({ url: 'https://dwell.example.com', appKey: 'app_...', version: '1.0.0' });
dwell.track('document_exported', { format: 'pdf' });
const limit = dwell.config.number('upload_limit_mb', 20);
```

Rust:

```rust
let dwell = Dwell::start(Config::new("https://dwell.example.com", "app_...", "1.0.0", folder));
dwell.track("document_exported", props! { "format" => "pdf" });
let limit = dwell.config().i64("upload_limit_mb", 20);
```

- `track` returns at once. There is nothing to wait for and no error to handle.
- Every config read needs a default, so an app always has a value.
- `Dwell.status()` shows waiting events, last successful send and dropped events, for a debug screen.
- `url` should be a domain the company owns. Then Dwell can move to another server without an app update.

## Life of an event

```text
track() ─► give it an ID and time ─► save on the device ─► send a batch ─► Dwell
                                          ▲                                 │
                                          │  keep, wait, try again          │
                                          └──── no valid receipt ◄──────────┤
                                                                            │
                                     delete from the device ◄── receipt ────┘
```

1. The event gets its ID and time once, when it happens. They never change on a retry.
2. It is saved on the device before any attempt to send.
3. About 20 events are sent together, or whatever is there after 30 seconds, or when the app goes to the background.
4. It is deleted from the device only after a receipt that names the batch.

**Why a receipt.** Hotel and airport networks answer any request with their own login page and the code 200. A library that trusts the code alone would delete data that never arrived.

## When sending fails

| Answer | What the library does |
| --- | --- |
| Receipt for the batch | Deletes the accepted events |
| Receipt that refuses some events | Deletes the accepted ones. Drops the refused ones, since they will never be valid, and counts them |
| No network, timeout, 5xx, or an answer that is not from Dwell | Keeps everything and tries again later |
| 429 or 503 with a waiting time | Keeps everything and waits that long |
| 413, too large | Splits the batch and tries again |
| 401 or 403, key refused | Keeps everything and tries once a day. The key may be fixed |

**Waiting time** starts at 10 seconds and doubles up to 1 hour, with a random part. It starts again from 10 seconds when the network returns or the app is opened.

**When Dwell comes back,** every device wants to send at once. The random part spreads them out, and the server answers 503 with a waiting time when its queue fills or too many requests are open. In the [phase 0 test](09-phase-0-results.md), 100,000 devices returning within one second were served in 17 s with this limit in the fast saving mode. In the safe mode it took longer than 60 s. New events and old events use the same path, so there is no special recovery mode to go wrong.

## What is kept, and for how long

| | Web | Desktop | Android |
| --- | --- | --- | --- |
| Where | IndexedDB | File in the app data folder | SQLite in private app storage |
| Largest size | 5 MB | 50 MB | 10 MB |
| Longest age | 90 days, decided by the server | The same | The same |
| Sender | One tab for all tabs | One process for all windows | WorkManager, when there is a network |
| At close | `fetch` with `keepalive` when the page is hidden | Short last attempt, else next start | WorkManager continues later |

At about 500 bytes for each event and 50 events a day, 5 MB is about 200 days. The age limit is reached first, except in very busy apps.

If the queue is full, ordinary events go first, oldest first. The next group is notification results. These are never removed to make room: consent, sign-in links, survey answers.

Consent, sign-in links and answers are also sent first after an outage.

### Details that cause real loss

- **Web, last send.** `sendBeacon` cannot send the app key's header, so `fetch` with `keepalive` is used. It is limited to 64 KiB, and the page may be gone before the answer ([MDN](https://developer.mozilla.org/en-US/docs/Web/API/RequestInit)). Events stay stored and are sent again on the next visit. Their IDs prevent double counting.
- **Web, no background sending.** The Background Synchronization API does not work in some major browsers ([MDN](https://developer.mozilla.org/en-US/docs/Web/API/Background_Synchronization_API)). A closed website sends nothing until the next visit.
- **Web, storage.** Browsers may clear ordinary storage when space is short ([MDN](https://developer.mozilla.org/en-US/docs/Web/API/Storage_API/Storage_quotas_and_eviction_criteria)). The library does not ask for permanent storage, since Firefox shows the user a question for it. The app may.
- **Desktop, crash while writing.** Each record has a length and checksum. A half-written last record is ignored.
- **Android, retry.** WorkManager's shortest wait is 10 seconds ([Android](https://developer.android.com/develop/background-work/background-tasks/persistent/getting-started/define-work)). Its queue of work survives a restart.
- **Android, backup.** The install ID and queue are excluded from the system backup. Otherwise a new phone restored from an old one would share its ID and send its events again.

## Time

A device clock can be wrong or change while events wait.

- Each event keeps the device's clock and a second clock that only counts forward since the device started.
- Each batch carries the device time of sending. The server compares it with its own and stores a corrected time beside the original.
- Reports use the corrected time.
- Finding repeated events uses the **original** ID and time. The corrected time can differ between two attempts, and would put two copies in different months, where they are never matched.
- Days that get late events are calculated again.

The server accepts events up to 90 days old. That matches what devices keep.

## While Dwell is down

| Part | What the app sees |
| --- | --- |
| Analytics | Nothing. Events wait |
| Config | Last known values, else the default in the code |
| Emergency off switch | **Does not reach devices.** Do not make it the only protection for something dangerous |
| Surveys | Those already downloaded can still appear until their end date. Answers wait |
| Notifications | Those already given to Google still arrive. New ones wait, see [08-notifications.md](08-notifications.md) |

## When only part of Dwell is down

| Down | Result |
| --- | --- |
| ClickHouse | Events are accepted into the queue. Reports are not available |
| PostgreSQL | Events are accepted, because app keys are also kept in memory. Answers, consent and sign-in links get 503 and wait on the device |
| Valkey | Events get 503 and wait on the device |
| Rust server | Everything waits on the device |

## Privacy

- Without consent, nothing is saved for sending. Events are not collected "for later".
- When consent is withdrawn, the waiting events are deleted from the device and the refusal is sent.
- After `reset`, waiting events keep the user they belonged to.
- When a user is deleted, the server refuses that user's late events from devices that were offline. For this it keeps one-way hashes of the user ID and the visitor IDs for 90 days, with the app and the time of the deletion.
- When a person says no on another device, the server refuses their events from here too, and the receipt says so.
- The queue is in the app's own storage and is not encrypted by Dwell. Never put passwords or payment data in events.

## Tests

- Stop Dwell for a day while devices create events. Afterwards, sent and stored totals match exactly.
- Stop each part in the table above in turn.
- Cut the connection after the server saved a batch and before the receipt arrives. Each event counts once.
- A login page answers 200 in place of Dwell. Nothing is deleted.
- Kill the app while it writes.
- Fill the queue. The dropped number reported equals the real one.
- Set the clock back a year, then correct it, with events waiting.
- 100,000 simulated devices return at the same moment.
- Restore an Android backup on a second device.
