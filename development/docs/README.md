# Dwell: project documents

Dwell is an open-source admin app that a product company hosts itself. It shows how people use the company's web, desktop and Android apps, changes those apps remotely, asks users for feedback, sends them notifications, and imports data from services such as Google Analytics and Search Console.

Phase 1 started on 2026-12-21. Research was done the same day.

| Document | Answers |
| --- | --- |
| [01-research.md](01-research.md) | Who it is for, competitors, privacy rules, name check, risks, sources |
| [02-architecture.md](02-architecture.md) | How it is built, stored, secured and tested; how each platform works |
| [03-features-and-design.md](03-features-and-design.md) | What each part does, metric definitions, admin screens, visual direction |
| [04-integrations.md](04-integrations.md) | Google Analytics, Search Console and other services: access, limits, order |
| [05-cross-platform.md](05-cross-platform.md) | How one person is followed across web, desktop and Android |
| [06-storage.md](06-storage.md) | Which databases, why, load estimates, path of an event |
| [07-client-libraries.md](07-client-libraries.md) | How apps use the libraries, and how no data is lost while Dwell is down |
| [08-notifications.md](08-notifications.md) | Push on Android through FCM, inbox on web and desktop, tracking |
| [09-phase-0-results.md](09-phase-0-results.md) | What the storage and outage tests proved, with numbers |
| [10-live-data.md](10-live-data.md) | What is live, over which connection, and what happens when it breaks |
| [11-location.md](11-location.md) | Country, region and city: how, how exact, and privacy |
| [12-team-access.md](12-team-access.md) | Team sign-in, login services, roles, protection, admin API |
| [13-design-system.md](13-design-system.md) | Colours, type, spacing, parts and the design audit of the admin app |
| [14-report-speed.md](14-report-speed.md) | How fast reports are with 10 million events, and what to do next |
| [15-library-design.md](15-library-design.md) | Exact behaviour of the Rust, web and Android libraries |
| [../TODO.md](../TODO.md) | Open decisions, phases and tasks |

## The plan in short

- **Admin app:** for the company's team. The users of its apps never sign in to Dwell.
- **Backend:** Rust. PostgreSQL for settings and people, ClickHouse for events, Valkey for the queue and cache.
- **Across platforms:** people are linked only by signing in, never by guessing.
- **Frontend:** the same stack and look as Learn: Astro, Svelte 5, TypeScript, and plain CSS variables.
- **SDKs:** Rust, TypeScript and Kotlin. REST for everything else.
- **Offline:** events wait on the device while Dwell is down.
- **Notifications:** push on Android, an inbox shown at the next visit on web and desktop.
- **Integrations:** a daily copy of data from services that have an API.
- **Several apps:** each app has its own settings. "All apps" counts a person once.
- **Live:** pages and running apps get changes over a WebSocket. Other services are as fresh as they allow.
- **Place:** country, region and city from the address, which is not stored.
- **Order:** analytics first, then config, integrations, Android, feedback, and notifications.

## Decided

| Date | Decision |
| --- | --- |
| 2026-12-21 | The name is Dwell |
| 2026-12-21 | Open source |
| 2026-12-21 | Rust backend; frontend as in Learn |
| 2026-12-21 | The portal is an admin app for the company, not a page for end users |
| 2026-12-21 | Integrations with Google Analytics, Search Console and other services with APIs |
| 2026-12-21 | PostgreSQL, ClickHouse and Valkey. Owner left the choice open; the phase 0 test confirmed it |
| 2026-12-21 | Apps keep data while Dwell is down and send it later |
| 2026-12-21 | Notifications: FCM on Android, a simple queue on web and desktop, with tracking |
| 2026-12-21 | Notification limits are set in the admin app, for the installation and for each app |
| 2026-12-21 | Public repository `aiyu-ayaan/Dwell` |
| 2026-12-21 | Several apps in one Dwell: own settings for each, and one merged view |
| 2026-12-21 | Screens use everyday words, for people without a technical job |
| 2026-12-21 | Country, region and city, shown on a world map |
| 2026-12-21 | Live data as much as possible, over WebSocket |
| 2026-12-21 | TypeScript for all new web code, no JavaScript |
| 2026-12-21 | Start phase 1 and the product folder structure; remove the experiment code |
| 2026-12-21 | Services behind nginx, which spreads the load; three Compose files: databases only, local build, released images |
| 2026-12-21 | HTTPS in Dwell itself. Team sign-in with a password, Google, Microsoft, Slack, GitHub or OpenID Connect, and roles for all or single apps |
| 2026-12-21 | AGPL-3.0-only for the server and admin app, MIT for the libraries and the API contract |

## Not planned

A hosted service, payments, ad attribution, session replay, and a sign-in page for end users. iOS, A/B tests and crash reports may come later.
