# What Dwell is

Dwell is an analytics and remote control app that a company hosts itself. Its team sees how people use the company's web, desktop and Android apps, changes those apps without an update, and reads what people write to them. The team signs in; the apps' users never do.

## The parts

- **App:** one product. It can run on `web`, `desktop` and `android`. Settings and controls belong to one app. `list_apps` gives the IDs.
- **App key:** public, sent by the library in the app. It can only send, never read. `get_app_keys`.
- **Event:** something that happened in an app, with a name like `document_exported` and optional custom fields. Events are never rewritten. `list_events`, `list_fields`.
- **Person:** somebody who signed in counts once on all devices. Everybody else counts once for each browser or installed app. Devices are never joined by IP address or device details.
- **Control:** a value an app reads that the team can change: on or off, a number, a text or JSON. See topic "controls".
- **Feedback:** problems, ideas and ratings that people sent from an app.

## How to work

1. `list_apps` first. Almost every tool needs an app ID.
2. Before you add an event or control to an app's code, look at `list_events` and `list_controls`, so that a name is not made twice.
3. To add Dwell to an app, save the result of `get_connect_file` as `dwell-services.json` and read the topic for its platform. An Android app can accept only listed builds (`list_android_builds`). An app must start and work when Dwell cannot be reached, so every control needs a value built into the app.
4. Never add numbers of days, platforms or apps to get people: each person counts once, so ask for the report you want. What each number means: topic "metrics".

## What this connection cannot do

A token does what its person allowed: read, or read and change, and never more than that person's role. Single people's data, the team, sign-in settings, privacy settings, new keys and deleting apps are only in the admin app.
