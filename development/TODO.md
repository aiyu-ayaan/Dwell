# TODO

> Frozen on 2026-12-24. Tasks and decisions are now tracked in Tasker, and phases in GitHub issues under [#9](https://github.com/aiyu-ayaan/Dwell/issues/9).

Status on 2026-12-22: phase 1 has started. Some phase 0 checks are still open. Documents: [docs/README.md](docs/README.md).

This file tracks all work on Dwell. Tick a task when it is done and checked, add new tasks to their phase, and update the status line and "Now" with every change.

## Now

- **Doing:** phase 1. Events go through nginx, intake, Valkey and writer into ClickHouse ([how to run](../deploy/README.md)). The admin service has sign-in, login services and roles ([12](docs/12-team-access.md)), with screens for everything that has data ([13](docs/13-design-system.md)). Custom fields and the controls (remote config) work from app to screen, with the conditions that Firebase has (#21). The server counts somebody who signs in on several devices once. Reports are a list of apps, and a dashboard for each app. The libraries for Rust, web and Android keep events, send them, sign people in, read controls and take feedback, each with an example app ([15](docs/15-library-design.md)). They are not published, and no real app uses them yet.
- **Waiting for the owner:** approval of the [mockups](mockups) and chart colours.
- **Next:** sign-in that the libraries notice by themselves (#25), then the first real app, then consent on the server.
- **Blocked:** comparing the admin screens waits for "Plan deck".

## Decisions needed from you

- [x] **Licence.** AGPL-3.0-only for the server and admin app, MIT for the libraries
- [ ] **"Plan deck".** You named it as the model for the admin app. It was not found. A link or screenshot is needed to compare the screens.
- [ ] **Hosted version (SaaS).** You asked on 2026-12-21 to think of it. The plan says self-hosted only, without payments. A hosted version needs separate companies in one Dwell, plans and limits, billing, and a data agreement. Proposed: finish the self-hosted product first, and keep one installation for each customer until then.
- [ ] **First app to connect.** Proposed: one of your own desktop apps, for example Unpack (Rust and Tauri).
- [ ] **Domain.** `dwellkit.dev` showed no registration on 2026-12-21.
- [x] **Name.** Dwell
- [x] **Open source.** Yes
- [x] **Stack.** Rust backend, frontend as in Learn
- [x] **Portal.** Admin app for the company's team
- [x] **Databases.** PostgreSQL, ClickHouse and Valkey, confirmed in phase 0
- [x] **Offline.** Apps keep data while Dwell is down
- [x] **Notifications.** FCM on Android, a queue on web and desktop, with tracking
- [x] **Notification limits.** Set in the admin app. They start as 3 promotions a week, quiet from 21:00 to 9:00, and agreement needed
- [x] **Several apps.** Own settings for each app, and a merged view of all
- [x] **Everyday words.** Screens are for people without a technical job
- [x] **Location.** Country, region and city, on a world map
- [x] **TypeScript.** All new web code, no JavaScript
- [x] **Live data.** As much as possible, over WebSocket
- [x] **HTTPS.** In Dwell's nginx, with the company's own certificate
- [ ] **Live connection on phones.** Proposed: off at first on Android, because it costs battery
- [x] **GitHub repository.** Public, `aiyu-ayaan/Dwell`. Phases are also on the dev board
- [x] **Integrations.** Google Analytics, Search Console, and others with APIs

## Project documents

- [x] Research report
- [x] Architecture, features and design, integrations
- [x] This tracker
- [x] `CLAUDE.md` summary for AI agents
- [x] `README.md`
- [x] `LICENSE` and `sdk/LICENSE`

## Research

- [x] Users, competitors and gaps
- [x] How each platform works
- [x] Privacy and Google Play rules
- [x] Name in registries and app stores
- [x] Limits of the first integrations
- [x] One person across web, desktop and Android ([05](docs/05-cross-platform.md))
- [x] Databases for heavy reads and writes ([06](docs/06-storage.md))
- [x] Offline delivery in the client libraries ([07](docs/07-client-libraries.md))
- [x] Notifications with FCM and an inbox ([08](docs/08-notifications.md))
- [ ] Trademark search for "Dwell"
- [ ] Talk to 5 to 10 developers of Tauri or Electron apps
- [ ] Open questions at the end of [04-integrations.md](docs/04-integrations.md)

## Phase 0: Prove the risky parts

Small throwaway experiments. Their code was removed on 2026-12-21 and is in git history.

- [x] Storage test from [06-storage.md](docs/06-storage.md): ClickHouse against PostgreSQL alone, 100 million events, writes and reports together
- [x] Storage failures: stop each store, count lost and repeated events
- [ ] One person on web, Tauri and Android: link by sign-in, then check the totals by hand
- [ ] Usage time in a Tauri app: focus, idle, sleep, and closing by force
- [x] Offline test with shortened times: break each part, compare sent and stored totals
- [ ] Offline test in a real browser with Claude in Chrome, and one full-day outage
- [ ] Import one week from Search Console and Google Analytics with a service account
- [x] Location test: true address behind proxies, known answers, 22 real addresses (now in [server](../server))
- [ ] Live connections: memory for 10,000 and 100,000, all returning at once, a lost hint ([10](docs/10-live-data.md))
- [ ] Location of home and mobile connections, with addresses whose place is known
- [x] Write the full SDK design for Rust, TypeScript and Kotlin ([15](docs/15-library-design.md)). The live connection is open
- [ ] Move the mockup scripts from JavaScript to TypeScript (`mock.js`, `data.js`, `check.js`, `tools/build-map.mjs` and the scripts inside the pages)
- [ ] Mock up Feedback, Messages, Website visitors, App store, Connected services and Settings
- [ ] Mock up Overview, Reports, Devices, Places, People, a person, Controls and Add app in Learn's style, with `/ui-ux-pro-max` and `/frontend-design:frontend-design`. Made in [mockups](mockups), waiting for the owner's approval
- [ ] Choose chart colours, checked for contrast and colour blindness

**Done when:** the databases are confirmed or changed, and you have approved the mockups.

## Phase 1: Analytics

- [x] API contract and shared test cases ([contract](../contract/README.md), [cases.json](../contract/cases.json), run by all three libraries)
- [x] Server: apps, keys, event intake, duplicate check, limits
- [x] PostgreSQL, Valkey queue, ClickHouse writer, nginx, Docker Compose files
- [x] Team: sign-in, invites, login services, roles, audit log (server)
- [ ] Try a real client at Google, Microsoft, Slack and GitHub. So far they were tested against a copy
- [x] Screens for sign-in, invite, team and login services
- [x] Admin app without purple or template parts, each screen audited in the browser ([13](docs/13-design-system.md#audit-on-2026-12-22))
- [ ] Second factor for passwords
- [ ] Publish the server image, which `docker-compose.yml` needs
- [x] One person on several devices counts once: `POST /v1/identify`, a key for each app, all reports, the page of a person, its export and deletion (server and admin app)
- [ ] Fill `consent`; refuse late events of deleted people
- [ ] Load test of the new server through nginx, as in phase 0
- [x] Install, visitor, user and session IDs; `reset` at sign-out; signed `identify`
- [ ] The libraries notice sign-in and sign-out by themselves, and the server accepts tokens of the app's own login service, so that an app needs no `identify` or `reset` in its code (#25)
- [ ] Privacy modes and consent state
- [x] Receipts that name the batch; waiting times for full queues
- [x] Rust SDK with offline queue and dropped-event count (#22). Not tried: Windows, macOS, a real Tauri app, a power cut
- [x] TypeScript SDK for web, Tauri and Electron, with the same queue rules (#23). Not tried: Firefox, Safari, a phone, a real Tauri app
- [x] An example app for each library with the real code: consent, events, sign-in, controls, feedback ([15](docs/15-library-design.md#examples))
- [x] Clock correction and events up to 90 days late, also when the clock changes while events wait
- [ ] Outage tests from [07](docs/07-client-libraries.md#tests) (run in every library, with shortened times; open: a real day, 100,000 devices at the same moment, an Android backup on a second device)
- [ ] Publish the libraries on crates.io, npm and Maven Central. Names and versions are the owner's decision
- [ ] Active users, usage time, retention, versions, in total and per platform
- [x] Custom fields: found in events, named by the team, values and numbers counted by hand in a test
- [x] Menu changes the page in place, without loading everything again
- [x] Reports and custom fields in one place: an event opens with its chart and its details
- [x] Reports: a list of apps, a dashboard for each app, ready-made custom fields
- [x] One address for `pnpm dev` and `pnpm start`, with the same data
- [x] `pnpm dev` runs without an image or page build, at http://localhost:4321 with its own data
- [x] Reports with 10 million events: a table of visits, no failed reports, and `pnpm bench` to measure them ([numbers](../docs/benchmark.md))
- [ ] The whole dashboard within 2 seconds with 10 million events. It takes 2.00 seconds now (6.5 before 2026-12-22), the slowest of 5 runs 2.07, and 2.11 while events arrive. So it is on the line, not safely under it ([plan](docs/14-report-speed.md))
- [x] Benchmark while events arrive, and with several apps
- [ ] Filter all reports by the value of a custom field
- [ ] Filter all reports by the value of a custom field
- [ ] Shared event list with warnings
- [ ] User export and delete in the API
- [ ] Admin app: sign-in, Overview, Analytics, with the two UI skills
- [ ] Nightly merge of changed months, daily removal of deleted people, also from the daily table
- [x] Limit on active requests
- [ ] Backup and restore
- [ ] CI

**Done when:** one real desktop app and one website send data for 30 days, and the retention numbers match a hand count.

## Phase 2: Remote config

- [x] Typed values, rules and percentage rollout, with values and versions per platform
- [x] Saved and built-in values in both SDKs, and in the Rust library
- [x] History, undo and audit log
- [x] Config screen, with ready-made starts and the code for the developer
- [x] Lines for a language, a system version and a detail of the app (the app has to send them)
- [x] Lines with a start and end, shares with decimals, the same people for several controls, the built-in value, bringing back deleted controls, limits, and 304 for apps that have the current values ([contract](../contract/README.md#ask-for-controls), #21)
- [ ] Shares for the person instead of the device after a sign-in ([05](docs/05-cross-platform.md))
- [ ] Run `deploy/test.sh` with the 304 answer through nginx

**Done when:** a feature in a real app is switched off remotely, and the app still starts without the network.

## Phase 3: Integrations

- [ ] Encrypted credentials and the daily import job
- [ ] Search Console
- [ ] Google Analytics
- [ ] Connections, and Search and traffic screens
- [ ] GitHub traffic

**Done when:** 14 days import without help, and an expired key shows a clear error.

## Phase 4: Android

- [x] Kotlin SDK: events, sessions, config, queue sent by WorkManager (#24). Tried on an emulator, not on a real phone
- [x] Data safety answers for app developers ([sdk/android](../sdk/android/README.md))
- [ ] Google Play reviews, vitals and reports
- [ ] Store screen

**Done when:** a real Android app sends correct data after process death and offline use.

## Phase 5: Users and feedback

- [ ] User list, filters and user page
- [ ] Platforms screen: mix, order, moves
- [ ] Surveys, triggers and pauses, once per person across platforms
- [ ] Popups for web, webview desktop and Compose
- [x] Team roles (built in phase 1)

**Done when:** a survey runs on all three platforms, and a deleted user leaves no data behind.

## Phase 6: Notifications

Inbox first. It needs no outside service and tests campaigns on every platform.

- [ ] Campaigns: text, audience, time, end, goal, test send
- [ ] Agreement to promotions, weekly limit, quiet hours, checked by the server for each person
- [ ] Settings screen for these limits: installation defaults, project values, audit log
- [ ] Inbox in the TypeScript, Rust and Kotlin SDKs
- [ ] `dwell-push`: Firebase Installation ID, permission, channels, taps
- [ ] Sender with speed limit, restart and removal of dead addresses
- [ ] Once per person across platforms
- [ ] Steps, click rate, goal rate and the group that gets nothing
- [ ] Campaign screens
- [ ] Check `AndroidConfigV2`: still a preview on 2026-12-21

**Done when:** one campaign reaches a person on web, desktop and Android, is shown once, and its numbers match a hand count.

## Phase 7: Public release

- [ ] Install guide and one-command setup
- [ ] API reference and a guide for each SDK
- [ ] Publish to crates.io, npm and Maven Central
- [ ] Security review

**Done when:** someone else installs it from the guide alone.

## Later

- [ ] Funnels
- [ ] Browser push for closed websites
- [ ] "Connect with Google"
- [ ] Chrome UX Report and Bing Webmaster
- [ ] A/B tests, crash reports, iOS
- [ ] Link a website visit to an install without sign-in
- [ ] ClickHouse on several machines
