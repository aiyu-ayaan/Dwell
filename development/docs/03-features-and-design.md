# Features and design

Status: proposed. Nothing is built.

## Who uses it

Dwell is the internal admin app of a product company. One place holds all its product data.

| Person | Question they bring |
| --- | --- |
| Founder or product manager | Are we growing, and do people come back? |
| Developer | Is the new version adopted? Can I switch this feature off now? |
| Support | What happened to this user? |
| Marketing | Which searches and pages bring people who stay? Did this campaign work? |

## Remote config

- Values: yes or no, number, text, JSON.
- Rules: platform, app version, system and its version, country, language, a start and end, details that the app sends, percentage of users with up to 4 decimals. The first line that fits decides.
- Something that is not known never fits. An app without a version number is neither old nor new, and a line about a language does not fit a device that sends none.
- A line, or everyone else, can get "the value built into the app". Then nothing is sent.
- Controls with the same word in "Same people as" give their shares to the same people. Otherwise each control picks its own.
- Start and end follow the clock of the server, because a device can have a wrong one.
- A deleted control can be brought back with its lines and history.
- Limits, the same as in [Firebase](https://firebase.google.com/docs/remote-config/parameters): 3,000 controls and 1,000,000 characters for each app.
- Left out on purpose: patterns (regular expressions), groups of controls, and lines for single installs. A list of installs is personal data, so it would also need export and deletion. An app can send a detail such as `tester` instead.
- Uses: feature switch, emergency off, minimum version, maintenance notice, announcement.
- Every change is recorded and can be undone in one click. Each control is published on its own.
- Config is readable by anyone with the app. Never put secrets in it.

## Analytics

| Metric | Definition |
| --- | --- |
| First open | First event of an install. This is what "install" means in Dwell |
| Active users | Distinct users with a foreground session in a day, week or month |
| Stickiness | Daily active users divided by monthly active users |
| Usage time | Foreground time without idle time. Shows average, median and 90th percentile |
| Retention | Share of a first-open group that returns on day 1, 7 and 30 |
| Lifecycle | New, returning, back after a break, gone quiet |
| Adoption | Users per feature and per app version |
| Funnel | Share of users who complete ordered steps. The time limit counts from the first step to the last |
| Custom field | A detail in the `props` of an event. For each value: distinct people who sent it, and how many events had it. If every value is a number, also lowest, median, average, highest and sum over events |

- A few long sessions distort an average, so the median always stands beside it.
- A person counts once across platforms only after signing in. Otherwise each install counts. Reports show the signed-in share.
- Retention is shown for any platform and for the same platform. See [05-cross-platform.md](05-cross-platform.md).
- **Filter by a custom field (proposed default):** every report of one app can count only people who sent a chosen value at least once, on any day and any platform. It then counts everything they did, not only the events with that value. So every definition above stays the same for a smaller group, and the group does not change with the days or the platform. Text, numbers and yes or no can be chosen, lists and objects cannot. The filter is part of the address. “Right now” and feedback on the Overview are not filtered, and say so.
- Uninstalls cannot be seen reliably. Dwell shows inactivity instead.
- Each number links to its definition: “How is this counted?” in the same card opens it. The texts are in `admin/src/lib/definitions.ts` and say what the server really counts. Change them together with this table.
- **Open question for the owner:** the table says that an active user has a session in the foreground. Today any event counts, also one that an app sends by itself, and Dwell does not check that the app was in front. The screen says so.

## Users

One page for each user: all platforms, devices and versions, sessions, timeline of events, config they receive, feedback they sent. The team can search, filter, export and delete.

End users do not sign in. When someone asks for their data, the team exports or deletes it here, or the company's own backend calls the API with a secret key from the settings of the app.

## Feedback

- Types: rating, recommendation score, single choice, text, bug report.
- Shown after an event, after a number of sessions, on a version, or to a percentage of users. The rules are those of remote config.
- Never on first open, never twice for the same person on any platform, and with a pause between surveys.
- A reply carries its version and platform. It carries recent events only if the user's consent covers it.

**Never lead from a survey to a store review.** Google Play forbids questions such as "Do you like the app?" before or during its review card ([Google](https://developer.android.com/guide/playcore/in-app-review)).

## Notifications

One campaign reaches Android by push, and web and desktop when the person is next active. Reports show sent, shown, opened, dismissed and goal reached. The company sets the limits for promotions, quiet hours and agreement in the admin app. See [08-notifications.md](08-notifications.md).

## Integrations

Imported data appears on the same time axis as Dwell's own data, always labelled with its source. See [04-integrations.md](04-integrations.md).

## Screens

| Screen | Shows |
| --- | --- |
| Overview | What happens right now, people, who comes back, time, latest feedback, imported totals, import errors |
| Reports | “All apps”: one card for each app with its people, a small trend and what people do most. A card opens the dashboard of the app: people day by day, what people do, custom fields, whether they come back, where they stop, whether they update, how long they stay, and how many are recognised on every device. “See more” opens the details of one card. An event has its own page, split by device or by a custom field. The details of “What people do” also hold the list of names, see [05-cross-platform.md](05-cross-platform.md) |
| Devices | Platform mix, order, moves, features compared |
| Places | World map, countries, regions and cities. See [11-location.md](11-location.md) |
| People | List, filters and one page per person |
| Controls | Remote config: values, rules, history |
| Feedback | Surveys and replies |
| Messages | Notifications, audience, results |
| Website visitors | Search Console and Google Analytics |
| App store | Google Play reviews, crashes and installs |
| Connected services | Services, last import, errors |
| Settings | Apps, keys, team, notification limits, privacy, audit log |

The app switcher holds "All apps", each app and "Add app". A platform filter and a date range stay at the top of every report. A page updates by itself and says when it is not live.

## Everyday words

The owner asked on 2026-12-21 that people without a technical job understand every screen.

- Everyday words come first. The developer's name for the same thing stands below in small letters, so both sides can talk about it.
- A heading asks the question the numbers answer. Each number has one sentence that explains it.
- What only a developer can do is a message to pass on. The code is folded away.
- The metric definitions above do not change, only their names on the screen.

| Definition | On the screen |
| --- | --- |
| Active users | People |
| Session | Visit |
| Usage time, median | Typical time per person |
| Retention, day 1, 7, 30 | Who comes back: next day, after 7 days, after 30 days |
| Stickiness | Out of 100 people, how many use it on a normal day |
| Funnel | Where people stop |
| Adoption | Which version do people have? |
| Config key, rule, default | Control, line, everyone else |
| Event | What people do |
| Event property | Custom field, a card on the dashboard of the app. “Add custom field” is there and in “All apps”, where it asks for the app first. A team ticks ready-made fields or makes its own. The app still has to send them |
| Remote config | Controls. The developer's name stands beside it in the menu |

## Visual direction

The look uses Learn's colours and type, laid out as a dense product dashboard. Mockups: [../mockups](../mockups). They wait for the owner's approval.

- **Colours:** the neutral greys and text colours from `learn/src/styles/global.css`: page `#15161a`, card `#1d1e22`, raised `#282a30`, hover `#34363e`, ink `#f4f4f2`, soft `#a9acb8`, focus `#8cbcff`, good `#6fd69a`.
- **Type:** Mona Sans at normal width. Learn's wide, heavy headings looked clumsy at dashboard size. Atkinson Hyperlegible Mono for IDs, keys and event names.
- **Not copied:** course colours and the memory-drawing colours. They have a meaning in Learn that does not exist here.
- **Different:** tighter spacing and smaller headings, because an admin app shows more at once. Equal-width digits only in long tables.
- **Main idea:** three platform lanes, always in the order web, desktop, Android. They show the overlap on Overview, the devices on a person's page, and who gets a value in Config.
- **Charts, proposed:** web `#338ced`, desktop `#e76624`, Android `#00a888`, everyone in ink. Apps use pale blue `#7cc4d4`, amber `#d28e05` and pink `#e24d8b`, always with their first letter. Both sets pass the contrast and red-green checks on the card colour. Blue and green are close for the rare blue-yellow colour blindness, so a platform always has its icon and name too.
- **Shares and heat tables** use greys, because each colour already means a platform.

**Skills for UI work.** Every mockup and screen is made with two skills, loaded before the work starts:

- `/ui-ux-pro-max` for layout, accessibility, charts and checks of states and contrast
- `/frontend-design:frontend-design` for the overall look, so that it does not feel like a template

Both give advice in general terms. This document decides: Learn's colours and type stay, whatever a skill suggests.

**No purple** anywhere, decided by the owner on 2026-12-22. Ink is the accent: the main button, the chosen tab and the chosen menu item.

Rules kept from Learn: no gradients or glow, no grids of identical cards, no labels in capitals, no motion that nobody started, and never colour as the only signal. Every chart has a table form. WCAG 2.2 AA contrast.

Every screen also needs its empty, loading, error and "import is late" state.

## Development apps and feedback device details (30.12.2026)

- An app can be a development app, chosen when it is added or in its settings. It is listed only in development mode and is never counted with live apps.
- Feedback shows the system, its version, the device model or browser, and the language. Feedback from older libraries has none.
- The browser tab shows the chosen app's icon or letter, and the Dwell logo for "All apps".
