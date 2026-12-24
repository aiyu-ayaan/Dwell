<p align="center">
  <img src="docs/logo.svg" alt="Dwell logo" width="96" />
</p>

# Dwell

<p align="center">
  <b>Self-hosted product analytics, remote controls, and in-app feedback for your web, desktop, and Android apps.</b><br>
  One person across all platforms, durable offline event queues, and live admin views — built with Rust (<code>dwell-server</code>), Astro, Svelte 5, Valkey, ClickHouse, and PostgreSQL.
</p>

<p align="center">
  <a href="https://github.com/aiyu-ayaan/Dwell/commits/master"><img src="https://img.shields.io/github/last-commit/aiyu-ayaan/Dwell/master" alt="Last commit" /></a>
  <a href="https://github.com/aiyu-ayaan/Dwell"><img src="https://img.shields.io/github/repo-size/aiyu-ayaan/Dwell" alt="Repo size" /></a>
  <a href="https://github.com/aiyu-ayaan/Dwell/stargazers"><img src="https://img.shields.io/github/stars/aiyu-ayaan/Dwell?style=flat" alt="GitHub stars" /></a>
  <img src="https://img.shields.io/badge/license-AGPL--3.0%20%2F%20MIT-282a30" alt="AGPL-3.0 and MIT" />
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Backend-Rust%20(Axum%20%2B%20SQLx)-B7410E?logo=rust&logoColor=white" alt="Rust Backend" />
  <img src="https://img.shields.io/badge/Admin-Astro%20%2B%20Svelte%205-FF3E00?logo=svelte&logoColor=white" alt="Astro and Svelte 5" />
  <img src="https://img.shields.io/badge/Storage-ClickHouse%20%7C%20PostgreSQL%20%7C%20Valkey-338ced" alt="ClickHouse, PostgreSQL, Valkey" />
  <img src="https://img.shields.io/badge/Platforms-Web%20%7C%20Desktop%20%7C%20Android-e76624" alt="Web, Desktop, Android" />
  <img src="https://img.shields.io/badge/Deploy-Docker%20Compose%20%2B%20nginx-00a888?logo=docker&logoColor=white" alt="Docker Compose" />
</p>

---

Dwell is an open-source admin app that a product company hosts itself to understand and operate its web, desktop, and Android apps after they ship.

**Self-hosted, privacy-first, and built for real outages.** Product apps buffer events locally when Dwell is unreachable, `intake` persists accepted batches to a durable Valkey stream before returning a receipt, `writer` streams batches into ClickHouse, and `admin` serves live WebSocket-backed dashboards, remote controls, and feedback triage behind `nginx`.

> **Current status:** `dwell-server` (single Rust binary running `migrate`, `create-app`, `invite-owner`, `create-owner`, `intake`, `writer`, and `admin`), the 19-page Astro + Svelte 5 admin app, client libraries for [Rust](sdk/rust), the [web, Electron and Tauri](sdk/web) and [Android](sdk/android), and the full Docker Compose + `nginx` stack are implemented and verified. The libraries are not on crates.io, npm or Maven Central yet. External integrations and push/inbox notifications are tracked in [`development/TODO.md`](development/TODO.md).

## Highlights

- **Cross-platform analytics without guessing**: Follow one person across **Web** (`#338ced`), **Desktop** (`#e76624`), and **Android** (`#00a888`) via explicit sign-in linking, with an **"All apps"** merged view that counts each person once.
- **Five-tab reports with CSV export**: Inspect *What people do* (events + CSV), *Who comes back* (retention cohorts + CSV), *Where people stop* (funnels), *Versions* (+ CSV), and *Time spent* (duration & heat map), filtered by app, date range (`7` / `30` / `90` days), and platform.
- **Places & Devices**: Country, region, and city breakdowns resolved locally from DB-IP (`city.mmdb`) without ever storing visitor IP addresses, alongside platform, OS, and screen-size distributions.
- **Remote Controls & Feedback**: Push remote configuration flags and values to running apps without shipping a new release, and triage in-app *Problem*, *Idea*, *Rating*, and *Other* feedback tagged by app and version.
- **Durable ingestion pipeline**: `intake` validates app keys and writes to Valkey configured with `appendfsync always` and `noeviction` — if the queue fills, `intake` returns `503` so client SDKs keep their events rather than dropping them silently.
- **Team access & OAuth/OIDC**: Role-based access (Owner, Member, and app-scoped permissions), invite links, audit log (`/settings/changes/`), and sign-in via password, Google, Microsoft, Slack, GitHub, or OpenID Connect.

## Screenshots

Live captures of the Dwell admin app (`1280×800`, seeded with `pnpm demo`):

<table>
  <tr>
    <td width="50%" align="center">
      <img src="docs/screenshots/overview.png" alt="Dwell Overview page" /><br />
      <sub><b>Overview</b> (<code>/</code>) — Active people, live WebSocket pulse, and app breakdown</sub>
    </td>
    <td width="50%" align="center">
      <img src="docs/screenshots/reports.png" alt="Dwell Reports page" /><br />
      <sub><b>Reports</b> (<code>/reports/</code>) — Events, retention, funnels, versions, and time spent</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" align="center">
      <img src="docs/screenshots/places.png" alt="Dwell Places page" /><br />
      <sub><b>Places</b> (<code>/places/</code>) — Country, region, and city breakdown via <code>city.mmdb</code></sub>
    </td>
    <td width="50%" align="center">
      <img src="docs/screenshots/devices.png" alt="Dwell Devices page" /><br />
      <sub><b>Devices</b> (<code>/devices/</code>) — Web, Desktop, and Android shares</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" align="center">
      <img src="docs/screenshots/people.png" alt="Dwell People page" /><br />
      <sub><b>People</b> (<code>/people/</code>) — Recent visitors and cross-platform profiles</sub>
    </td>
    <td width="50%" align="center">
      <img src="docs/screenshots/feedback.png" alt="Dwell Feedback page" /><br />
      <sub><b>Feedback</b> (<code>/feedback/</code>) — In-app Problem, Idea, Rating, and Other inbox</sub>
    </td>
  </tr>
</table>

## Speed

<p align="center">
  <img src="docs/benchmark.svg" alt="Chart of report times with 10 million events: the whole app dashboard takes 2.0 seconds, before it took 6.5, and with 5 people at once 2.0 instead of 13.6" />
</p>

Measured on one laptop with made-up events. All numbers and the method are in [docs/benchmark.md](docs/benchmark.md), and `pnpm bench` repeats them on your computer.

## Client libraries

| Platform | Library | Guide | Example |
| --- | --- | --- | --- |
| Rust desktop programs, Tauri | crate `dwell` | [sdk/rust](sdk/rust/README.md) | [`examples/desktop.rs`](sdk/rust/examples/desktop.rs) |
| Websites, Electron, pages in Tauri | package `dwell-sdk` | [sdk/web](sdk/web/README.md) | [`example/`](sdk/web/example) |
| Android (Kotlin) | `dwell`, `dwell-feedback` (Compose) | [sdk/android](sdk/android/README.md) | [`example/`](sdk/android/example) |

- **Nothing is recorded before the person agrees.** Your app asks and calls the library with the answer.
- **Offline is normal.** Events wait on the device and are deleted only after a receipt. A full queue counts what it drops.
- **Remote controls and feedback** need no consent for usage data. The web and Android libraries have a feedback dialog that you can change.
- **One person on several devices** counts once when your app calls `identify` with the ID token of its login service (Firebase, Auth0, Keycloak or another with OpenID Connect) or a token that your backend signs, and `reset` at sign-out. An app without sign-in skips both, and each install counts as one person.
- **Planned:** the libraries notice sign-in and sign-out by themselves, so your app needs no such code ([#25](https://github.com/aiyu-ayaan/Dwell/issues/25)). This is not built yet.

The libraries are not published to crates.io, npm or Maven Central, so for now they are used from this repository. Tried so far: automated tests, headless Chrome, Electron on Linux and an Android emulator. Not yet tried: Windows, macOS, Firefox, Safari, a real phone and a real Tauri app.

## Quick start

### Run the full stack locally (`pnpm start`)

Requires **Docker** (with Compose v2) and **Node 22+ / pnpm 12**:

```bash
pnpm start   # generates .env + localhost TLS cert, builds & starts all containers on https://localhost:8443
```

Open `https://localhost:8443` and sign up to create the first owner account (accept the self-signed localhost certificate warning). To stop the stack while keeping database volumes:

```bash
pnpm stop
```

### Daily development (`pnpm dev`)

The databases run in Docker from ready images. The services run with cargo and the pages with Astro, at `http://localhost:4321`: no image and no page build. It needs Rust too, and its data is apart from `pnpm start`. A change in `admin/src` shows at once. After a change in Rust, start it again.

```bash
pnpm dev       # Ctrl+C ends it, the databases run until "pnpm stop"
pnpm demo      # optional, while "pnpm dev" runs: adds Fieldnote, Scan and Boards with made-up people
pnpm bench     # optional: how long reports take with 10 million made-up events, see docs/benchmark.md
pnpm test      # clippy, all Rust tests, the admin app (tests, check, build), the web library, and Android when ANDROID_HOME is set
```

### Production deployment (`docker-compose.yml`)

See [`deploy/README.md`](deploy/README.md) for the full production checklist. In short:

1. Copy `.env.example` to `.env`, set strong secrets, and back up `DWELL_SECRET_KEY` (required to decrypt stored OAuth/integration credentials).
2. Run `./server/scripts/fetch.sh` to download DB-IP `city.mmdb` into `server/data/`.
3. Place your TLS certificate chain (`cert.pem`) and private key (`key.pem`) in `deploy/certs/`.
4. Set `DWELL_LISTEN=0.0.0.0:443`, `DWELL_LISTEN_HTTP=0.0.0.0:80`, and `DWELL_PUBLIC_URL=https://your.domain` in `.env`.
5. Start the stack and invite the first owner:
   ```bash
   docker compose up -d --wait
   docker compose run --rm migrate invite-owner you@example.com
   ```

## App surfaces & navigation

The admin app (`admin/`) comprises **19 Astro pages** built with Svelte 5 and plain CSS variables, sharing a sticky filter bar (`?app=&days=&platform=&sent=&is=`) and live WebSocket updates:

<p align="center">
  <img src="docs/surfaces-and-flow.svg" alt="Dwell admin UI surfaces and user flow" />
</p>

| Group | Route | Role |
|---|---|---|
| **Door** | `/sign-up/`, `/sign-in/`, `/invite/`, `/new-password/` | First-owner setup, password + OAuth/OIDC sign-in, team invites, password reset |
| **Understand** | `/` *(Start)* | **Overview**: active people, live WebSocket pulse, app & platform summary cards |
| **Understand** | `/reports/` | **Reports**: a list of apps, and a dashboard for each app (what people do, custom fields, who comes back, where people stop, versions, time spent) + CSV export |
| **Understand** | `/devices/` | **Devices**: Web, Desktop, and Android platform shares, OS versions, and screen sizes |
| **Understand** | `/places/` | **Places**: country, region, and city distributions resolved from `city.mmdb` |
| **Understand** | `/people/`, `/people/person/` | **People & Person**: visitor directory and individual cross-platform event timelines |
| **Act** | `/controls/` | **Controls**: manage remote configuration flags/values pushed to apps |
| **Act** | `/feedback/` | **Feedback**: triage in-app *Problem*, *Idea*, *Rating*, and *Other* submissions |
| **Set up** | `/settings/`, `/add/`, `/settings/app/` | **Apps**: app cards, create new apps, manage platforms, timezones, and keys |
| **Set up** | `/settings/team/`, `/settings/logins/`, `/settings/account/`, `/settings/changes/` | **Team & Security**: RBAC roles & invites, OAuth/OIDC providers, account profile, and audit log |

## Architecture

Dwell compiles into a single Rust binary (`dwell-server`) started with a subcommand per service so each component scales and restarts independently behind `nginx`:

<p align="center">
  <img src="docs/architecture.svg" alt="Dwell system architecture and data flow" />
</p>

- **Server (`server/`, binary `dwell-server`)**:
  - **`intake`** (`:8080`, 2 replicas by default): validates app keys, checks payloads (`check.rs`, `feedback.rs`, `controls.rs`), resolves location via DB-IP `city.mmdb` in memory, appends to the Valkey stream (`queue.rs`), and returns an immediate receipt.
  - **`writer`** (`1+` replicas): consumes Valkey stream groups and batches analytics rows into ClickHouse (`writer.rs`).
  - **`admin`** (`:8081`, serves `admin/dist`): serves the admin API (`reports.rs`, `people.rs`, `controls.rs`, `feedback.rs`, `apps.rs`, `team.rs`, `providers.rs`, `session.rs`, `sign_in.rs`, `access.rs`), encrypts stored credentials with `DWELL_SECRET_KEY`, and pushes live updates over WebSocket.
  - **CLI subcommands**: `migrate` (PostgreSQL + ClickHouse schema setup), `create-app`, `invite-owner`, `reset-second-factor`, and `create-owner`.
- **Admin UI (`admin/`)**: Astro + Svelte 5 + TypeScript + plain CSS (`global.css`), communicating with `admin` over `/api/*` and live WebSockets.
- **SDKs (`sdk/`)**:
  - **`sdk/rust`**: crate `dwell` for desktop programs and the Rust side of Tauri.
  - **`sdk/web`**: package `dwell-sdk` for websites, the Electron main process, and pages in Electron and Tauri, with a feedback dialog.
  - **`sdk/android`**: Kotlin library `dwell`, and `dwell-feedback` with a Compose dialog.
  - All three keep events on the device until a receipt arrives, record nothing before consent, read remote controls, and run the same cases from [`contract/cases.json`](contract/cases.json). Each has an example app.
- **Deployment (`deploy/`, `docker-compose*.yml`, `scripts/dwell.ts`)**: Three Compose topologies — `docker-compose.local.db.yml` (databases only), `docker-compose.local.yml` (local full build), and `docker-compose.yml` (released images) — plus `deploy/make-cert.sh`, `deploy/demo.ts`, `deploy/backup.sh` and `deploy/restore.sh`, and their tests `deploy/test.sh` (outages) and `deploy/test-backup.sh`.

## Privacy & security

- **No IP addresses stored**: `intake` resolves visitor IPs to country/region/city in memory using the local `server/data/city.mmdb` file and discards the IP immediately; `nginx` error logging is disabled after startup so visitor IPs are not written to disk.
- **Zero silent data loss**: Valkey runs with `--appendonly yes --appendfsync always --maxmemory-policy noeviction`. When `QUEUE_MEMORY` is full, `intake` responds `503` so client SDKs retain their queued events.
- **Network isolation & hardened containers**: PostgreSQL, ClickHouse, and Valkey live on an internal-only Docker network (`inside`) with no external exposure; `dwell-server` containers run `read_only: true`, `cap_drop: [ALL]`, and `no-new-privileges: true`.
- **Encrypted secrets & scoped access**: Stored OAuth/integration secrets are encrypted with `DWELL_SECRET_KEY`, and team access is enforced server-side (`Owner`, `Member`, and per-app roles).

## Related docs

- [`development/docs/README.md`](development/docs/README.md) — Project overview, decisions, and doc index (`01-research.md` through `15-library-design.md`)
- [`deploy/README.md`](deploy/README.md) — Docker Compose services, environment variables, and production setup
- [`development/TODO.md`](development/TODO.md) — Phase roadmap and task tracking
- [`docs/benchmark.md`](docs/benchmark.md) — How fast the reports are, how it was measured, and what was not measured

## License

- **Server, admin app, and deployment**: [`AGPL-3.0-only`](LICENSE). Anyone offering a modified version over a network must share its source.
- **SDKs (`sdk/`) and shared API contract**: [`MIT`](sdk/LICENSE). Closed-source apps may include them.
