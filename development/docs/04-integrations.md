# Integrations

Status: proposed. Limits were checked on 2026-12-21, on the linked pages unless marked.

## What importing can and cannot do

- **Totals, not people.** Google Analytics reports and Search Console return grouped numbers. They cannot be joined to a Dwell user. They can be compared by day, country, page, platform or version where both sides have it.
- **Numbers will differ.** Google Analytics and Dwell count sessions and users by different rules. Show them side by side with their source. Never add them together.
- **Data arrives late.** Show the last complete day for each source.
- **Copying keeps history.** Some services drop old data quickly. A daily copy keeps it.

## Services

| Order | Service | Brings | Access | Limits that matter |
| --- | --- | --- | --- | --- |
| 1 | [Search Console](https://developers.google.com/webmaster-tools/v1/how-tos/all-your-data) | Searches, clicks, impressions, position | Service account or OAuth, read-only | Data after 2 to 3 days; 25,000 rows per request; 50,000 rows per day of data |
| 1 | [Google Analytics](https://developers.google.com/analytics/devguides/reporting/data/v1/quotas) | Visitors, sources, pages, conversions | Service account or OAuth, read-only | 200,000 tokens per property per day; 14,000 per project per hour |
| 2 | [GitHub traffic](https://docs.github.com/en/rest/metrics/traffic) | Views, clones, referrers | Fine-grained token | Only the last 14 days, so import daily |
| 2 | [Google Play reviews](https://developers.google.com/android-publisher/reply-to-reviews) | Reviews with text | Service account or OAuth | 200 reads per hour; ratings without text are missing |
| 2 | [Google Play vitals](https://developers.google.com/play/developer/reporting/metricset-intro) | Crash and freeze rates | Google Cloud project | Not opened in full; read as a search extract |
| 2 | [Google Play reports](https://support.google.com/googleplay/android-developer/answer/6135870) | Installs, ratings | Files in Google Cloud Storage | Monthly CSV files in UTF-16, posted after 3 to 7 days |
| 3 | [Chrome UX Report](https://developer.chrome.com/docs/crux/api) | Real page speed | API key | 28-day rolling average |
| 3 | [Bing Webmaster](https://learn.microsoft.com/en-us/bingwebmaster/getting-access) | Bing searches | OAuth or API key | Limits not checked |

**Candidates, APIs not checked:** App Store Connect, Microsoft Store, Stripe, Sentry, Cloudflare, npm and crates.io downloads, Discord and Slack messages.

A service is added only when it has an official API whose terms allow this use. No scraping.

## Signing in to Google

**Use a service account first.** The company creates one in its own Google Cloud project, gives its email address read access to the property, and uploads the key to Dwell. It needs no public callback address, which suits a self-hosted app.

Add OAuth ("Connect with Google") later. It has two costs for a self-hosted app:

- Each company must register its own Google app, because an open-source program cannot keep a shared secret.
- While that app is in "Testing", external sign-ins expire after 7 days ([Google](https://developers.google.com/identity/protocols/oauth2)).

Google's review process for OAuth apps was not checked.

## How an import runs

1. A daily job asks for each day since the last complete import, plus the last few days again, because late numbers change.
2. Rows are replaced for that source and day, so running twice does no harm.
3. On a quota error, wait and continue later. On refused access, stop and show it on Connections.
4. The first import goes back as far as the service allows.

Each service is one Rust module with the same three jobs: check access, list properties, fetch a day. Plugins loaded at run time are not planned.

## Sending data out

Firebase Cloud Messaging carries Android notifications, see [08-notifications.md](08-notifications.md). It receives the text and the device address, not analytics.

Outgoing webhooks for new feedback and config changes are useful later. Sending Dwell events to Google Analytics is not planned: it would pass user data to a third party.

## To check before building

- How far back Search Console and Google Analytics history goes through the API
- Whether each service's terms allow long-term storage of the imported data
- The setup steps for each service, tried with a real account
