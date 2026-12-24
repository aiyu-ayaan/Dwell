# One product on every platform

Status: on 2026-12-21 the server part is built: `POST /v1/identify` ([contract](../../contract/README.md)), a key for each app, and reports that count a signed-in person once. On 2026-12-22 the libraries send it, with `reset` at sign-out. On 2026-12-25 the server also takes ID tokens of an app's login service. On the same day the server learned to take consent and to delete a person everywhere; the libraries do not send consent yet. Moving a link is not built. Sources were read on 2026-12-21. Points without a link are design choices to test.

## The problem

Anna finds the product on its website, signs up, installs the desktop app at work and the Android app on her phone. Dwell must show one person with three installs, not three people. It must also not guess, because a wrong link mixes two people's data.

## Rule: link only through sign-in

- Storage is not shared. A desktop webview keeps its own data folder, apart from the browser ([Microsoft](https://learn.microsoft.com/microsoft-edge/webview2/concepts/user-data-folder)). Each install starts as a stranger.
- The company's own user ID is the only link. Google calls User-ID its most accurate method, because it uses data the company collects itself ([Google Analytics](https://support.google.com/analytics/answer/10976610)).
- PostHog says the same from the other side: it can merge what it is told to merge, and cannot infer that two IDs are one person ([PostHog](https://posthog.com/docs/product-analytics/identity-resolution)).
- Dwell never links by IP address, device model, screen size or similar signals.

**What this cannot do:** someone who uses three platforms and never signs in counts as three. Reports therefore show how many of the counted people are signed in, for each platform.

## Four IDs

| ID | Means | Changes when |
| --- | --- | --- |
| Install ID | One copy of the app on one device or browser | Reinstalled, or storage cleared |
| Visitor ID | One person on that install, not signed in | Someone signs out |
| User ID | The company's own ID for a person | Never |
| Session ID | One visit on one platform | After a period without use |

Every event keeps the IDs it had when it happened. Events are never rewritten.

## Signing in and out

1. Before sign-in, events carry the install ID and visitor ID.
2. At sign-in the app calls `identify` with a token signed by the company's backend, or with the ID token of its login service. The token holds the user ID. Dwell stores the link from visitor to user.
3. Reports look up the link when they run. Earlier events of that visitor then belong to the user without changing stored data.
4. At sign-out the app calls `reset`, which makes a new visitor ID. Without this, two people on one computer become one. PostHog and Mixpanel both advise it ([PostHog](https://posthog.com/docs/product-analytics/identify), [Mixpanel](https://docs.mixpanel.com/docs/tracking-methods/id-management/identifying-users-simplified)).

**Planned (#25):** the library follows the app's own login, so the app calls neither `identify` nor `reset`. The server part is built: it accepts tokens of a login service, see below. The rule above stays: only a sign-in links people.

### Tokens of a login service

The settings of an app name one login service: Firebase, Auth0, Keycloak or another with OpenID Connect. Its ID tokens are then accepted, so the company's backend needs no change. The answers for apps are in the [contract](../../contract/README.md#say-who-signed-in).

- **Two ways, two checks.** RS256 and ES256 are checked only with the public keys of the login service, HS256 only with the key of the company's backend. A token cannot choose another key, bring its own, or name an address for one.
- **One ID.** `sub` counts as it is, whichever way it came. An app that uses both ways has to use the same ID in both. Dwell never guesses that two IDs are one person. After a change to another login service with other IDs, people count again as new ones.
- **The admin service reads the keys** and saves them in PostgreSQL. The intake has no way out of its network and finds them there, as it does with app keys. So a request from an app never makes Dwell call another server.
- **When keys are read:** at saving, each hour, and when a token names a key that is not known. Then the intake answers 503 and leaves a note, and the admin service reads again. It asks at most once a minute for each app, however many forged tokens arrive.
- **New key or forged token?** If the saved keys were read more than a minute after the token was made (`iat`), its key would be among them. Then the answer is 403, else 503.
- **While the service cannot be reached,** the last keys stay for as long as it takes. The settings show it after two hours. Keys that the service no longer lists stop working within about an hour.

| Situation | Result |
| --- | --- |
| Same user signs in on a second platform | Same person, one more install |
| Second user signs in on a shared computer | Two people, one install |
| A visitor already linked to one user signs in as another | The first link stays. A new visitor ID starts |
| Two user IDs turn out to be one person | Never merged automatically. An owner can merge them, and it is recorded |
| Offline sign-in | The link is queued with the events and applied when they arrive |
| User is deleted | All installs, links, events, answers and exports of that user. Late events and old sign-ins are refused for 90 days. A new sign-up is a new person |

## Counting across platforms

| Metric | Across platforms | Per platform |
| --- | --- | --- |
| Active users | Each person once. The total can be lower than the sum of the platforms | People active there |
| Retention | Came back on **any** platform | Came back on the **same** platform |
| Usage time | Overlapping time counts once | Full time there |
| Sessions | Not merged. One session belongs to one platform | Sessions there |
| Funnel | Steps may happen on different platforms, for people signed in | Steps there |

For both kinds, the group of a platform is the people who started there. Showing both kinds matters. A person who moves from web to desktop looks lost on the web and is not lost at all.

Reports that only a cross-platform product needs:

- **Platform mix:** share of people using one, two or three platforms, and their retention.
- **Order:** which platform people start on, and which they add next.
- **Moves:** people who stopped on one platform and stayed on another.
- **Feature by platform:** the same event compared, for the people who have that platform.

A day follows the project's time zone on every platform. Otherwise a person who travels gains or loses a day.

## One event list

Each product has one list of event names used by every platform, for example `document_exported`. The platform is a property, never part of the name. Dwell warns when an unknown event arrives, or when a platform sends a different type for a property. An event is never refused for this.

How it works (proposed defaults):

- An app starts without warnings. Somebody who may change the app starts the list with the names that have arrived so far. Only later names cause a warning. Comparing can be stopped, and the names stay.
- A name can get a title, which every page then shows, and a note for the team.
- Warnings cover the last 7 days, so a corrected mistake goes away by itself. `app_opened` comes from the libraries and never causes one.
- Types are compared for each event and property: text, number, yes or no, and list or object. Two types on one platform count as well.

## Config on several platforms

- A key has one default, and can have a different value for each platform.
- Rules compare versions **within** a platform, because web 5.1 and Android 2.3 are unrelated.
- A feature can have a first version for each platform. Android may lag behind the web while it waits for store review.
- Percentage rollouts use the user ID when there is one, so a person gets the same value everywhere. Before sign-in they use the install ID.
- A value can therefore change at sign-in. This is a known problem without a perfect answer: hashing by device is stable at sign-in, but differs between a person's devices ([PostHog](https://posthog.com/docs/feature-flags/device-bucketing)). Each rollout chooses: **same for the person** (default) or **stable on the device**. Built so far: stable on the device.

## Feedback on several platforms

- A survey is asked once for each person, not once for each platform. An answer or a refusal applies everywhere.
- The pause between surveys is also shared.
- An offline device can still show a survey that was answered elsewhere. The server keeps both replies and marks the second.
- A survey can be limited to people who use two or more platforms.

## Consent on several platforms

- Before sign-in, consent belongs to the install.
- After sign-in, a refusal anywhere applies to the person everywhere. An agreement on one device does not switch on tracking on another that has not asked.
- Export and delete cover all platforms of the person.

How the server does it, since 2026-12-25 ([contract](../../contract/README.md#say-what-somebody-allows)):

- A choice of somebody signed in is also theirs. The last no of a person is kept apart, so a later yes of somebody else on a shared computer does not end it.
- A no that was said on a device before sign-in becomes the no of the person who signs in there. The next person on that device does not get it.
- **Proposed:** a person who said no on one device can say yes on another, signed in and later. It counts on that device only.
- Which choice is newer is decided by the corrected time. Two choices of one device are compared by the clock of the device.
- The server also refuses events of a person who said no elsewhere, until the device has learned of it. It works from memory, so also while PostgreSQL is down.
- Consent is kept for each app. A no in one app says nothing about another app of the company.

## Every kind of app

| App | How it connects | Watch out for |
| --- | --- | --- |
| Website, single-page app | TypeScript SDK | Page changes without reload; several tabs are one session |
| Installed web app (PWA) | TypeScript SDK | Shown as its own kind, by display mode |
| Tauri | Rust plugin and TypeScript | The Rust side owns the IDs and session. The webview must not create a second install |
| Electron | TypeScript in the main process | Same rule: the main process owns the IDs, all windows share one session |
| Native Rust desktop | Rust SDK | The app draws the survey itself |
| Android | Kotlin SDK | A webview inside the app must use the app's IDs |
| Command-line tool | Rust SDK | One run is not a session. Count runs. Off by default is the respectful choice |
| Company's backend | REST with the secret key | Events belong to a user ID and have no install |
| iOS, macOS, .NET, Python | REST for now | No offline queue unless the app builds one |
| Flutter, React Native | REST for now, own SDKs later | One code base, but still report the real platform |

## From website to app

Linking a website visit to a later install, without sign-in, needs an ID carried in the download or deep link. PostHog describes the same method ([PostHog](https://posthog.com/docs/product-analytics/identity-resolution)). Dwell leaves it for later: it needs consent, and store installs lose the link easily. Sign-in covers most of the value.

## Tests

- The story of Anna: three platforms, one person, correct totals in every report above.
- Two people on one computer.
- Sign-in while offline, with events arriving late and in the wrong order.
- Web and desktop used at the same time.
- A Tauri app counts one install, not two.
- After deletion, no platform's data remains.
