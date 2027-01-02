# Dwell

Dwell is an open-source admin app that a product company hosts itself. Its team sees how people use the company's web, desktop and Android apps, changes those apps remotely, collects feedback, sends notifications, and imports data from Google Analytics, Search Console and other services with APIs.

**Status:** phase 1, started on 2026-12-21. Product code lives in `server/`, `sdk/`, `contract/` and `deploy/`; events are taken in and stored, and the admin app has reports, custom fields, controls, feedback, people and settings; the Rust, web and Android libraries work, but are not published and no real app uses them yet; there is no `experiments/` folder. Phase 0 still has open tasks in Tasker.

## Track work in Tasker

The main task list is the Tasker project `All Projects` > `Dwell` (MCP server `tasker`). Read it before starting work.

- Phases are milestones. Add new tasks to the phase they belong to, and mark one done only when it is checked.
- Record every decision on the "Decisions" page, and keep "Status and now" current.
- Each phase is also a GitHub issue under the tracking issue #9. Track the same work there.
- Decisions belong to the owner. Do not close or assume one that is still open (tasks labelled `decision`).
- `development/TODO.md` is frozen since the move on 2026-12-24. Do not add to it.

## Documents

The guides for users of the repository stay here:

| Read | For |
| --- | --- |
| `deploy/README.md` | Compose files, services, commands, settings |
| `contract/README.md` | The request apps send, and every answer |

Development documents are pages in the Tasker project `Dwell` (`pXE7qmGmVkAjI`), under "Development documents".
Read one with `get_item` (kind `note`, the ID below). Write changes there first.

| Page | ID | For |
| --- | --- | --- |
| Dwell: project documents | `nfKqMxEUOfMxY` | The plan in short, and what is decided |
| Status and now | `ncp9ujRZdHl3G` | Where the work stands |
| Decisions | `nUsHXAQRtfcg2` | Every decision since the move |
| 01 Research | `n1eer4Ji0JcVt` | Audience, competitors, privacy, name, risks |
| 02 Architecture | `nipL1SuMd8wnp` | Stack, data model, platforms, API, security, tests |
| 03 Features and design | `n63rn_jZMWD9a` | Features, metric definitions, screens, visual direction |
| 04 Integrations | `nEmWAJahRq7fW` | Outside services, their access and limits |
| 05 One product on every platform | `nrlmxW5nn6Jof` | One person on web, desktop and Android |
| 06 Storage | `nXdmeZToWfZ69` | Databases, load, path of an event, deletion |
| 07 Client libraries and offline delivery | `nZNzGffO8EaKd` | Library use, offline queue, retries, outages |
| 08 Notifications | `nl6XZG0NAml4C` | FCM, inbox, campaigns, tracking |
| 09 Phase 0 results | `nGr_e1vqY86-0` | Measured numbers and corrections to the plan |
| 10 Live data | `nABz4u6_dGRQT` | WebSocket, what is live, broken connections |
| 11 Location | `nH5HwJksNzwce` | Country, region, city, accuracy, privacy |
| 12 Team access | `nRgabjPZr2GPr` | Team sign-in, login services, roles, admin API |
| 13 Design system | `nOZ3wlUGOuOAb` | Tokens, parts to use again, moving between pages |
| 14 Report speed | `nzsN27iAawi4-` | Report speed with 10 million events |
| 15 Design of the client libraries | `nkJ99jNGI9e0F` | Exact behaviour of the Rust, web and Android libraries |

The design book of the same project says what Dwell is and holds its global rules. Mockups are files on the
"Dwell mockups" page (`n2dls9SY-5BNV`). `development/` stays: it is the public copy for contributors, who cannot open Tasker. When a page in
`development/docs/` changes in Tasker, make the same change in the file.

When a decision changes, update the page, the "Decisions" page and the design book in the same change.

## Stack

Proposed unless marked as decided.

- **Services (decided):** nginx in front, then one Rust program started once for each service (`intake`, `admin`, `writer`, `migrate`). A new service is a new command, not a new crate.

- **Backend:** Rust (decided). Axum. PostgreSQL with SQLx for settings and people, ClickHouse for events and imported metrics, Valkey for the queue and cache. Confirmed by the phase 0 test.
- **Admin app:** the same as `../learn` (decided): Astro, Svelte 5, TypeScript, plain CSS variables, pnpm. The Rust server serves the built files.
- **SDKs:** Rust, TypeScript and Kotlin, with REST for other platforms (decided).
- **Folders:** `server/`, `deploy/`, `sdk/{rust,web,android}/`, `admin/`, `contract/`, `development/`. Rust crates are one Cargo workspace; on NTFS set `CARGO_TARGET_DIR` to a Linux disk.

## Run and check

- Databases only: `docker compose -f docker-compose.local.db.yml up -d --wait`, then `cargo run -p dwell-server -- <migrate|create-app|invite-owner|intake|admin|writer>`.
- Whole product: needs `.env` in the repository root, from `.env.example`, and `./deploy/make-cert.sh` once. `docker compose -f docker-compose.local.yml up -d --build --wait`, then `./deploy/test.sh`.
- Before a commit: `cargo clippy --workspace --all-targets` and `cargo test --workspace`. The location tests need `server/scripts/fetch.sh` once, the admin tests need the databases.
- Commit each small finished step on its own.

## Rules

- The admin app is for the company's team. Its end users never sign in.
- The server applies config and survey rules. SDKs receive final values.
- People are linked across platforms only by signing in. Never by IP address or device details.
- Events are never rewritten. Links between IDs are applied when a report runs.
- Survey answers, consent and deletions go straight to PostgreSQL, never through the queue.
- Unique people are counted from people. Never add up daily, platform or app totals.
- Apps must start and work when Dwell cannot be reached.
- A library deletes an event from the device only after a receipt that names its batch. Dropped events are counted and reported.
- Valkey runs with `appendfsync always`. Numbers of events never come from the daily table, because repeats count twice there.
- An event's ID and original time never change on a retry.
- Use Firebase Installation IDs, never FCM registration tokens.
- Notification limits, quiet hours and the need for agreement are settings in the admin app, never fixed in code or in an SDK. A refusal by the person always wins.
- A person gets a campaign once across all platforms.
- Click rate is opened divided by shown, never by sent.
- Settings and controls belong to one app. "All apps" compares them and never edits several at once.
- Show live data wherever the source allows it, and say clearly when a page is not live. Events still go in batches with a receipt, never only over the WebSocket.
- Use a visitor's address only to find the place, then drop it. Never store or log it, also not in nginx. A place with fewer than 10 people is not named, except countries on request: in the order of the alphabet, without numbers.
- Screens use everyday words. The developer's name for a thing comes second, in small letters.
- Every admin route asks `access.rs` and has a line in the table of `server/tests/admin/access.rs`.
- Never connect a login to a person by email address. Only by invite or while signed in.
- App keys are public. They must never read analytics or user data.
- Imported data stays separate from events and always shows its source. Never add its totals to Dwell's own.
- Service credentials are encrypted, and imports use read-only access where offered.
- Every feature that stores user data must also support export and delete.
- A survey never leads into a Google Play review.
- Use the metric definitions in the Tasker page "03 Features and design". Do not invent others.
- `sdk/` and `contract/` are MIT, everything else is AGPL-3.0-only. Never copy code from the server or admin app into them. Their dependencies must allow use in closed-source apps.
- For any UI work, mockups included, load the skills `/ui-ux-pro-max` and `/frontend-design:frontend-design` first. The visual direction in the Tasker page "03 Features and design" wins where they disagree.
- Debug the admin app, mockups and web library in a real browser with Claude in Chrome (skill `/claude-in-chrome`): console, network requests, and the page at 390 and 1440 pixels.
- Write TypeScript, never JavaScript: admin app, web SDK, scripts, config files and mockups. Use `strict`, and no `any` without a comment that says why. Built `.js` output is not committed.
- Use pnpm, never npm.
- State what was not checked. Never invent numbers, sources or test results.
