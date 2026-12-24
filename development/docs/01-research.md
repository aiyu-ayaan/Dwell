# Research

Date: 2026-12-21. Status: research done, no code written. Features, architecture and integrations moved to their own documents on the same day, see [README](README.md).

Labels: **[S]** = read in a cited source. **[J]** = design judgement or general platform knowledge, not checked against a source for this report.

## 1. Summary

Dwell covers everything after an app is installed: changing its behaviour remotely, seeing how it is used, and asking users what they think. It covers web, desktop and Android from one backend.

- **Best opening: desktop.** Firebase's C++ desktop support is a beta meant for development workflows, "not for publicly shipping code" [S1]. Aptabase supports desktop well, but by design cannot report monthly active users or per-user retention [S2].
- **Main threat: PostHog.** It already has analytics, flags and surveys, with a large free tier [S3]. Do not compete on feature count.
- **Position:** an open-source, self-hosted admin app where a product team sees all its data: real retention, remote config and feedback from its own apps, beside imported data from Google Analytics, Search Console and others.
- **Hardest problem:** retention needs a persistent ID, and a persistent ID brings consent duties. Design this first.

## 2. Who it targets

| Priority | User | Why they would choose Dwell |
|---|---|---|
| 1 | Indie developers and small teams shipping Tauri, Electron or native Rust desktop apps | Weakest existing coverage; Rust SDK is a natural fit |
| 2 | The same teams with an Android or web version | One view across platforms |
| 3 | Product companies that want their usage, search and store data in one place they host | One admin app instead of five consoles |

Not targets at first: enterprises (SSO, SLAs), ad attribution, marketing-site analytics, and games. [J]

This ranking comes from gaps in competing products. No users have been interviewed, so demand is unproven.

## 3. Competitors

| Product | Strength | Gap Dwell can use |
|---|---|---|
| PostHog | 1M events, 1M flag requests and 1,500 survey responses free each month [S3] | Self-hosting is officially unsupported, suggested only below about 300k events, and paid features are cloud-only [S4] |
| Firebase | Remote Config with real-time updates; default choice on Android | Desktop is development-only [S1]; In-App Messaging docs list iOS, Android and Flutter, not web [S5]; no self-hosting |
| Aptabase | 17 SDK platforms including Tauri, Electron, Kotlin and web; from $10/month | No MAU, per-user retention or user-level funnels [S2]; its site lists no remote config or surveys |
| Countly | Closest in scope: web, mobile, desktop, remote config, in-app ratings [S6] | Lite has a non-commercial licence [S6]; Flex starts at $175/month [S7] |
| OpenPanel | Funnels, retention and profiles; self-hosted (vendor's own claim) | Its README lists A/B testing but no remote config or surveys. Dwell needs a similar set of databases, so setup is not an advantage |
| OptiPrism | Product analytics written in Rust | Retention still on its roadmap; last push October 2024 [S8] |
| Betterlytics | Rust and ClickHouse, active | Aimed at web analytics |
| GrowthBook, Formbricks | Strong in flags and surveys respectively | Each covers one part [J] |

Countly is the product to study most closely. Its Lite page lists surveys, cohorts and retention among plugins [S7], but which edition includes each one was not confirmed.

## 4. Privacy

| Mode | Stores | Retention available |
|---|---|---|
| Anonymous | No persistent ID | Not per user |
| Install ID | Random resettable ID, no account | Yes, per install |
| Identified | App's user ID | Yes, across devices |

Built on 2026-12-25 (which mode is the start is proposed): each app has the choice "forget devices after each visit" in its settings, which is the anonymous mode. Without it the mode is install ID, and it becomes identified for people who sign in, once a way to sign in is switched on. In every mode the libraries save nothing before a yes.

Recommendation: ask the developer to choose a mode explicitly, and build consent state into every SDK from the first version.

- **EU:** the EDPB adopted final guidelines on ePrivacy Article 5(3) in October 2024. They broaden which device-access techniques are considered.
- **France:** CNIL exempts audience measurement from consent under conditions: inform users, allow objection, limit the purpose to measurement or A/B testing, no cross-checking with other data, one publisher, truncated IP, 13-month tracker life [S9]. Retained data is limited to 25 months according to secondary sources. Identified mode, or joining feedback to usage, probably falls outside this. [J]
- **India:** DPDP Rules were notified in November 2025. Law firms date the main consent and fiduciary duties to **May 2027**, which could fall close to launch.

Each company that runs Dwell is responsible for its own users' data. Dwell supplies the tools: consent state, export and delete. This is not legal advice.

## 5. Name check

**Keep "Dwell".** It is short and fits: "dwell time" is how long someone stays.

| Check | Result on 2026-12-21 |
|---|---|
| crates.io `dwell` | Free |
| npm `dwell` | Taken by an unrelated package; `dwell-sdk`, `dwell-client`, `dwellkit` free |
| npm `@dwell` scope | No packages at the names tried; ownership of the scope unknown |
| `dwell.app`, `dwell.dev`, `dwellkit.com`, `usedwell.com` | Registered |
| `dwellkit.dev`, `getdwell.dev` | No registration found |
| App stores | Several apps named Dwell, including a Bible audio app and a home organiser |
| Direct analytics competitor named Dwell | None found |
| Trademarks | **Not checked** |

The word is common, so search ranking will be hard. Suggested set: product **Dwell**, crate `dwell`, npm `dwell-sdk`, domain `dwellkit.dev`.

## 6. Risks

| Risk | Response |
|---|---|
| PostHog's free tier removes the price argument | Compete on desktop, one view across platforms, supported self-hosting and data ownership |
| Scope is effectively six products, now that integrations and notifications are included | Follow the phases in [TODO](../TODO.md); ship each one alone |
| Four programs are harder to host than one | One Docker Compose file, small-server settings, tested upgrades |
| Notifications annoy users and lead to uninstalls | Agreement, weekly limit and quiet hours on by default, opt-out rate in every report |
| Desktop market may be small | Test demand with 5 to 10 Tauri or Electron developers |
| Inaccurate time or retention destroys trust | Publish definitions; test clocks, sleep, crashes and offline use |
| Holding other people's user data | Self-hosted only; no hosted service is planned |

## Sources

- [S1] https://firebase.google.com/docs/cpp/setup and https://firebase.google.com/docs/cpp/learn-more
- [S2] https://aptabase.com/llms.txt
- [S3] https://posthog.com/pricing.md
- [S4] https://posthog.com/docs/self-host
- [S5] https://firebase.google.com/docs/in-app-messaging (search extract)
- [S6] https://github.com/Countly/countly-server
- [S7] https://countly.com/lite and https://countly.com/pricing
- [S8] https://github.com/optiprism-io/optiprism
- [S9] https://www.cnil.fr/en/sheet-ndeg16-use-analytics-your-websites-and-applications

Read only as search extracts, not opened in full:
- OpenPanel: https://openpanel.dev/articles/self-hosted-product-analytics and https://github.com/Openpanel-dev/openpanel
- Betterlytics: https://github.com/betterlytics/betterlytics
- EDPB Guidelines 2/2023: https://edpb.europa.eu/system/files/2024-10/edpb_guidelines_202302_technical_scope_art_53_eprivacydirective_v2_en_0.pdf
- CNIL 25-month limit: https://truendo.com/en/blog/what-is-audience-measurement-cookies-consent-exemption
- India DPDP Rules: https://pib.gov.in/PressReleasePage.aspx?PRID=2190655 and https://www.khaitanco.com/sites/default/files/2025-11/ERGO%20-%20Digital%20Personal%20%20Data%20Protection%20Rules%20-%2015%20November%202025.pdf
