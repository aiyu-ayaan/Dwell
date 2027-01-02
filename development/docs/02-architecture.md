# Architecture

Status: events are taken in and stored since 2026-12-21. Everything else is proposed. How to run it: [deploy/README.md](../../deploy/README.md).

## Summary

The server is split into services behind nginx: one takes in events, one writes them to ClickHouse, and later ones serve config, imports and the admin app. All are the same Rust program, started with a different command. Three stores stand behind them.

```text
 YOUR APPS                        DWELL                                  TEAM
 Web        TypeScript SDK ─┐    ┌ Rust server ─────────┐
 Desktop    Rust or TS SDK ─┤    │ intake, config,      │
 Android    Kotlin SDK ─────┼──► │ surveys, privacy,    │ ◄────────►  Admin app
 Others     REST ───────────┘    │ reports, admin API,  │             (static files)
                                 │ daily import         │
 SERVICES                        └──┬───────┬────────┬──┘
 Google Analytics ─┐                │       │        │
 Search Console ───┼──► import   Valkey  ClickHouse  PostgreSQL
 GitHub, Play, ... ┘             queue,  events,     team, projects, config,
                                 cache   imports     surveys, users, consent
```

## Stack

| Part | Choice | Why |
| --- | --- | --- |
| HTTP | Axum | Also the API choice in Learn's plan |
| Settings, people and accounts | PostgreSQL with SQLx | Exact, and safe with many changes at once |
| Team sign-in | Own sessions in PostgreSQL, OpenID Connect and GitHub | About 60 lines, against two libraries tied to other versions of SQLx. See [12-team-access.md](12-team-access.md) |
| Events and imported metrics | ClickHouse | Made for reports over many rows |
| Queue, cache, live counts | Valkey, or Redis | Takes in bursts and sends ClickHouse large groups |
| Services | One program, one command for each service | Each can be stopped, updated and multiplied alone, with one image to build |
| Entrance | nginx | Spreads requests over copies, limits them, and is the only open port |
| Setup | Docker Compose | All programs, one command |
| Admin app | Astro, Svelte 5, TypeScript, CSS variables, pnpm | The same as Learn |
| API types | `ts-rs`: Rust types are the source | Also Learn's plan |
| API description | One OpenAPI file | For REST users and SDK authors |

Reasons, load estimates and the path of an event are in [06-storage.md](06-storage.md).

**Rust and the frontend.** The server, the imports and the desktop SDK are Rust. The admin app and web SDK are TypeScript, and the Android SDK is Kotlin.

## Admin app

Learn is a static site with little live data. Dwell is the opposite, so one thing differs:

- Astro builds the page shells as static files. Svelte islands load all data from the admin API.
- Project and user IDs are not known at build time. They go in the address as a query, for example `/user?id=...`.
- The Rust program serves the built files, so the server needs no Node.js.

## Repository layout

```text
Dwell/
├── server/            Rust: all services and the tables (AGPL-3.0-only)
├── deploy/            nginx, settings and the test of the whole product
├── sdk/
│   ├── rust/          crate `dwell`
│   ├── web/           npm `dwell-sdk`
│   └── android/       Kotlin: `dwell` and `dwell-push`
├── admin/             Astro and Svelte
├── contract/          Shared event types, later the OpenAPI file and test cases for all SDKs
└── development/       research, decisions, TODO
```

## Language rules

- **Server and Rust SDK:** Rust.
- **Everything for the web:** TypeScript with `strict`: the admin app, the web SDK, build scripts, config files and tests. No hand-written JavaScript.
- **Web SDK package:** written in TypeScript and published as built JavaScript with type files, so apps without TypeScript can use it too.
- **Android SDK:** Kotlin.

The mockups were made before this rule and still use JavaScript. New mockup code is TypeScript.

## Data model

The words changed with the mockups on 2026-12-21 (proposed): what other documents call a project is now an **app**, and its web, desktop and Android versions are its **platforms**.

| Record | Holds |
| --- | --- |
| App | One product, for example Fieldnote, with its keys, controls, limits and privacy settings. Nothing is shared between apps |
| Platform | The web, desktop or Android version of an app |
| Install | Random ID, app, platform, first and last seen |
| Visitor | A person on one install before sign-in, and the user it was linked to |
| User | ID given by the company's app, traits |
| Event | Unique ID, name, properties, platform, install, visitor, user, session, device time and server time |
| Session | Foreground time, version, OS, place |
| Config | Key, type, default, rules, version history |
| Survey, Answer | Questions, trigger and rules; reply with its context |
| Campaign | Text, audience, time, end, goal |
| Notification settings | Limits for the installation, and changes for each app |
| Push address | Firebase Installation ID of an install, permission, last refresh |
| Message state | What one person did with one campaign |
| Connection | Service, encrypted credentials, last import, last error |
| Imported metric | Source, day, metric, dimensions, value |
| Channel | Discord, ntfy or email address for news to the team, encrypted; paused, last error |
| Waiting message | One piece of feedback that a channel still has to get |
| Team member | Role: owner, editor or viewer, for all apps or single apps |
| Audit entry | Who changed or viewed what, and when |

Imported metrics are separate from events, because most services return totals and not people. See [04-integrations.md](04-integrations.md).

## Platforms

How one person is followed across platforms is in [05-cross-platform.md](05-cross-platform.md).

| | Web | Desktop | Android |
| --- | --- | --- | --- |
| SDK | TypeScript | Rust; TypeScript for Electron; both for Tauri | Kotlin |
| Install ID | Random, in `localStorage` | Random, in the app data folder | Random, in app storage |
| Usage time | Page visible and recently active | Window focused, not idle, not asleep | App in the foreground |
| Offline queue | IndexedDB | File | SQLite, sent by WorkManager |
| Last send | `sendBeacon` when the page is hidden | On exit, or at next start | When the app leaves the foreground |
| Popup | Page elements in a shadow root | Webview; a native Rust app draws it from survey data | Compose, with a View wrapper |
| Main risk | Ad blockers and cleared storage lower retention | Many windows, tray-only use, no common interface toolkit | Process death, battery limits, store rules |

**The server applies the rules.** It returns final config values and the surveys to show. SDKs stay small, and the same rule is not written three times.

**Kotlin is written by hand.** [UniFFI](https://github.com/mozilla/uniffi-rs) can generate it from Rust, but that adds native libraries for each processor type, and little logic is left to share.

### Google Play rules

- An app or SDK may not download executable code from outside Google Play ([policy](https://support.google.com/googleplay/android-developer/answer/16559646)). Config switches features that were already shipped.
- The app developer answers for the SDKs inside the app. IDs that can be reset must not be linked to permanent hardware IDs ([policy](https://support.google.com/googleplay/android-developer/answer/10144311)). Dwell publishes ready answers for the Data safety form.
- Apps with accounts need deletion in the app and through a web link ([policy](https://support.google.com/googleplay/android-developer/answer/13327111)). The delete API supports both.

## API

| Used by | Can do | Key |
| --- | --- | --- |
| Apps | Send events, get config, surveys and messages, send answers and push address | Public app key |
| The company's backend | Export and delete users: `GET`, `DELETE /v1/people?user=` ([contract](../../contract/README.md#export-and-delete-people-from-the-companys-backend)) | Secret key of the app |
| Admin app | Everything the role allows | Team sign-in |

## Security

- App keys are public. They cannot read analytics or user data.
- Client events can be forged. Never use them for billing.
- `identify` needs a token signed by the company's backend or by the app's login service. Otherwise anyone could write to another user's record. How the second is checked is in [05-cross-platform.md](05-cross-platform.md#tokens-of-a-login-service).
- The secret key of the company's backend is saved only as a hash and shown once. It works only on `/v1/people`, never with a browser of another website, and each use is in the change log. The user ID is in the query, because nginx logs the address without it.
- Service credentials are encrypted. The encryption key is given to the server at start and is never stored with the data. If the key is lost, services must be connected again.
- Imports use read-only access wherever the service offers it.
- Opening a user page or exporting data writes an audit entry.
- The visitor's address is used to find a place and is then thrown away. It is never stored or logged. See [11-location.md](11-location.md).
- Limits on request rate, body size and property count. Every event is checked against a schema.
- Webhooks and connections must not reach private network addresses. For the login services of apps this is checked at each connection, after the name was looked up, and no redirect or proxy is followed. Whoever runs Dwell can allow networks with `LOGIN_NETWORKS`.

## All apps together

The company sees each app alone, or all apps as one.

- A person counts once in "All apps" if they sign in to each app with the same account. The company says at setup whether an app shares its accounts.
- People are never found by adding up the apps. Visits and events can be added.
- Settings and controls belong to one app. "All apps" shows them side by side and never edits several at once. A copy to another app is separate from then on.

## Live data

The admin app and running apps get changes over a WebSocket. Events still travel in batches with a receipt. See [10-live-data.md](10-live-data.md).

## Notifications for the team

An owner adds up to 20 channels for the whole installation: a Discord webhook, an ntfy topic or an email address over SMTP.

- The intake writes the feedback and one waiting line for each channel in one statement, so nothing is lost while a service is down, and the app never waits for it. Only new feedback of live apps counts. A paused channel gets no lines.
- The admin service looks every 5 seconds. Lines are claimed in the database, so several copies never send at once. A crash right after sending can send a message twice.
- One message holds up to 10 pieces of feedback, an email up to 50. After a message the channel rests for 5 seconds, email for 5 minutes. After a failure it waits 1 to 60 minutes, and gives up what is older than a day.
- A channel is saved only after a test message went through. Its address and password are encrypted and never shown again.
- Discord accepts only Discord's own hosts, and mentions are off. ntfy needs HTTPS, and email always uses TLS. Both follow the rule for private networks.
- The text that people wrote goes to the chosen service. The person, place and device do not.

## Reliability

- Apps work without Dwell, and keep their events until Dwell confirms them. The rules are in [07-client-libraries.md](07-client-libraries.md).
- Every event has a unique ID, so sending it twice counts once.
- Device clocks are often wrong, so events keep the device time and a corrected time.
- The server accepts events once they are in the queue. The queue is saved to disk before Dwell confirms. Answers, consent and deletions are saved in PostgreSQL first.
- Backups cover PostgreSQL and ClickHouse, and are tested by restoring them.

## Tests

- **Contract:** every SDK runs the same cases from `contract/`.
- **Metrics:** small event sets with hand-counted retention, active users and usage time.
- **Cross-platform:** the cases in [05-cross-platform.md](05-cross-platform.md).
- **Offline and notifications:** the cases in [07](07-client-libraries.md) and [08](08-notifications.md).
- **Time:** sleep, clock changes, crashes, offline use, time zones.
- **Deletion:** after deleting a user, no table or file holds their data. Backups follow their own expiry.
- **Imports:** recorded responses, including expired access, quota errors and late corrections.
- **Admin app:** checked at 390 and 1440 pixels, by keyboard, as in Learn.
- **In a real browser:** the admin app and web library are debugged with Claude in Chrome: console errors, network requests, stored queue, going offline and back.

## AI agents and connecting apps (26.12.2026, not released)

- `POST /mcp` in `admin`: stateless streamable HTTP with a member's agent token. Tools call the admin routes as that member, and can make an app and check its connection. The guide topic `onboarding` is the whole setup step by step.
- `GET /api/apps/{id}/connect-file` gives `dwell-services.json`.
- Switch `app.only_listed_builds`, off by default. Then `platform: android` needs `x-dwell-pass`, other requests must name a platform of the app, and a refusal is 503 with `retry-after` and `x-dwell-challenge`. A consent that only says no needs no pass.
- `POST /v1/attest` checks the Key Attestation chain (Google's roots are bundled) and gives a pass for 6 hours. `admin` reads Google's revocation list every hour into `revoked_key`, because `intake` cannot reach out.
