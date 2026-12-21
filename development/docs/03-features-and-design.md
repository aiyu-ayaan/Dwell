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
- Rules: platform, app version, OS, country, language, percentage of users.
- Uses: feature switch, emergency off, minimum version, maintenance notice, announcement.
- Every change is recorded and can be undone in one click.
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

- A few long sessions distort an average, so the median always stands beside it.
- A person counts once across platforms only after signing in. Otherwise each install counts. Reports show the signed-in share.
- Retention is shown for any platform and for the same platform. See [05-cross-platform.md](05-cross-platform.md).
- Uninstalls cannot be seen reliably. Dwell shows inactivity instead.
- Each number links to its definition.

## Users

One page for each user: all platforms, devices and versions, sessions, timeline of events, config they receive, feedback they sent. The team can search, filter, export and delete.

End users do not sign in. When someone asks for their data, the team exports or deletes it here, or the company's own backend calls the API.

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
| Overview | Active users, retention, usage time, latest feedback, imported totals, import errors |
| Analytics | Events, retention, funnels, versions, usage time |
| Platforms | Platform mix, order, moves, features compared |
| Users | List, filters and one page per user |
| Config | Keys, rules, history |
| Feedback | Surveys and replies |
| Campaigns | Notifications, audience, results |
| Search and traffic | Search Console and Google Analytics |
| Store | Google Play reviews, crashes and installs |
| Connections | Services, last import, errors |
| Settings | Projects, keys, team, notification limits, privacy, audit log |

A project switcher, a platform filter and a date range stay at the top of every screen.

## Visual direction

The look is Learn's, so the two apps read as one family.

- **Colours:** the neutral greys and text colours from `learn/src/styles/global.css`: page `#1d1e22`, panel `#282a30`, raised `#34363e`, ink `#f4f4f2`, soft `#bcbec8`, focus `#8cbcff`, good `#6fd69a`.
- **Type:** Mona Sans for text with wide headings. Atkinson Hyperlegible Mono for IDs, keys and event names.
- **Not copied:** course colours and the memory-drawing colours. They have a meaning in Learn that does not exist here.
- **Different:** tighter spacing and smaller headings, because an admin app shows more at once. Numbers use equal-width digits.
- **Charts:** need their own small set of colours, checked for contrast and colour blindness. Not chosen yet.

**Skills for UI work.** Every mockup and screen is made with two skills, loaded before the work starts:

- `/ui-ux-pro-max` for layout, accessibility, charts and checks of states and contrast
- `/frontend-design:frontend-design` for the overall look, so that it does not feel like a template

Both give advice in general terms. This document decides: Learn's colours and type stay, whatever a skill suggests.

Rules kept from Learn: no gradients or glow, no grids of identical cards, no labels in capitals, no motion that nobody started, and never colour as the only signal. Every chart has a table form. WCAG 2.2 AA contrast.

Every screen also needs its empty, loading, error and "import is late" state.
