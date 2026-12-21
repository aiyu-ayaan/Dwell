# Dwell

An admin app that a product company hosts itself, to run its web, desktop and Android apps after they are installed.

**Status: planning.** There is no product code yet, only [experiments](experiments/phase-0).

## What it will do

- **Analytics:** active users, usage time and retention, for one person across all platforms
- **Remote config:** change apps without a release
- **Feedback:** short surveys inside the app
- **Notifications:** push on Android, an inbox on web and desktop, with click rates
- **Integrations:** Google Analytics, Search Console, GitHub, Google Play and others
- **Offline:** apps keep their data while Dwell is down and send it later

Backend in Rust. Admin app in Astro and Svelte. Libraries for Rust, TypeScript and Kotlin, and REST for everything else.

## Documents

- [Plan and decisions](development/docs/README.md)
- [Tasks](development/TODO.md)

## Licence

- Server, admin app and everything else: [AGPL-3.0](LICENSE). Anyone who offers a changed version over a network must share its source.
- Libraries in `sdk/`, and the API contract they share: [MIT](sdk/LICENSE). Closed-source apps may include them.
