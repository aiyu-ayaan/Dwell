# API contract

MIT. The format between apps and the server, used by the server and the SDKs. The Rust types in `src/lib.rs` are the source. `cases.json` holds the test cases that every library runs.

## dwell-services.json

The admin app gives one file for each app, to be put into the app. It is the same for all platforms, and everything in it is public:

```json
{ "app": "Notes", "url": "https://dwell.example.com", "appKey": "app_..." }
```

`url` is where the requests below go, `appKey` is their `x-app-key`, and `app` is the app's name for people. Readers ignore fields they do not know. A missing or broken file never stops the app: nothing is sent, and the library's status says why.

### Android builds that must prove themselves

An app can say that only its listed Android builds may send. Then every request with `"platform": "android"` needs the header `x-dwell-pass`, and requests with a platform that the app does not have are not taken. Without a good pass the answer is **503** with `retry-after`, so the library keeps everything (a consent request that only says no needs no pass), and for Android also the header `x-dwell-challenge`.

To get a pass, make a new EC key in `AndroidKeyStore` with the challenge as its attestation challenge, and send its certificates:

```http
POST /v1/attest
x-app-key: app_…

{ "challenge": "…", "chain": ["base64 DER, the new key first", "…"] }
```

| Answer | Meaning |
| --- | --- |
| 200 `{"pass": "…", "expires_in": 21600}` | Send it as `x-dwell-pass` |
| 409 `{"error": "not_listed"}` | The team has not allowed this build. It now shows in the admin app |
| 422 `{"error": "…"}` | The proof does not count: `unlocked`, `software`, `root`, `revoked`, `challenge` and others |

This needs a phone with hardware attestation and a locked bootloader. Emulators, unlocked or rooted phones and most phones before Android 8 cannot send to such an app. The web and desktop cannot prove anything, so their numbers can still be made up by anyone who has the public key.

## Send events

`POST /v1/batch`, header `x-app-key: app_...`

```json
{
  "batch": "0192…", "sent_at": 1766300000000, "install": "7c9e…", "platform": "web",
  "events": [
    { "event_id": "0192…", "ts": 1766299990000, "visitor": "1b4e…", "session": "9f3c…",
      "name": "document_exported", "version": "2.1.0", "props": { "format": "pdf" } }
  ]
}
```

All IDs are UUIDs. Times are milliseconds since 1970 on the device clock. `event_id` and `ts` never change on a retry.

| Answer | Meaning |
| --- | --- |
| 200 with `{"batch": "...", "accepted": 1, "refused": []}` | Saved. Delete the events of this batch. `refused` lists event IDs that will never be valid; delete and count them too. Two more lists may follow, see below |
| 200 without a receipt for this batch | Not from Dwell. Keep everything |
| 401 | Unknown or revoked key. A new key works after about 10 seconds |
| 400, 422 | The batch does not have this format. A mistake in the library |
| 413 | More than 1 MB or 1,000 events. Split the batch |
| 429, 503 | Wait for the seconds in `Retry-After`, then send again |

An event is refused when its name is empty or longer than 100 characters, its version is longer than 50, its properties are larger than 8 KB, or it is older than 90 days.

The receipt can also have these lists. They are left out when they are empty, and an older library may ignore them. The events of these visitors are in `refused` as well.

| List | Meaning |
| --- | --- |
| `deleted_visitors` | These visitors were deleted. If the present visitor is among them, start a new visitor, as after a sign-out. For 90 days nothing with the old one is accepted |
| `refused_visitors` | These people said no to analytics on another device. See [consent](#how-a-device-learns-of-a-no-from-elsewhere) |

`props` holds custom fields: any JSON object, best with text, numbers, or true and false. A batch with an event nested more than about 120 levels is refused whole with 400, so the libraries stop at 20. They appear in the admin app by themselves, under the name used here, up to 100 characters each. A field should keep one kind of value, because numbers mixed with text have no average. Never send names, email addresses or passwords in a field.

## Say who signed in

`POST /v1/identify`, header `x-app-key: app_...`

```json
{ "install": "7c9e…", "visitor": "1b4e…", "platform": "web", "token": "eyJ…" }
```

A person who does this on each device counts once. An ID without a signature is never accepted, because the app key is public. `token` is a JWT of one of two kinds, and an app may use both. Its `alg` decides which check runs:

| `alg` | Who made it | Checked with |
| --- | --- | --- |
| `RS256`, `ES256` | The login service that the app uses anyway, for example Firebase Authentication, Auth0 or Keycloak. It is the **ID token** (OpenID Connect), not the access token | The public keys of the service that is chosen in the settings of the app. `iss`, `aud`, `sub`, `exp` and `iat` are needed; `nbf` counts when it is there |
| `HS256` | The company's backend, after a sign-in | The key for sign-ins of the app, which never goes into an app. `sub` is needed, `exp` is best there too |

Everything else is refused, also `none`. Keys and addresses in the head of a token are ignored.

`sub` is the ID of the person, up to 200 characters, never an email address. It counts as it is: **the same `sub` is the same person, whichever way it came.** An app with both ways has to use the same ID in both, or one person counts twice.

| Answer | Meaning |
| --- | --- |
| 200 with `{"visitor": "...", "refused_purposes": []}` | Linked. `refused_purposes`: what this person refuses, see [consent](#how-a-device-learns-of-a-no-from-elsewhere). An older server leaves it out. Sending it again changes nothing. Events from before count too |
| 403 with `{"error": "expired"}` | The token was too old when it arrived. Ask the app for a fresh one at once and send that |
| 403 with `{"error": "refused"}` | The token is wrong: another service, another client ID, a wrong signature, not valid yet, or no `sub`. Never send it again. A new token helps only at the next sign-in or start |
| 403 with `{"error": "off"}` | This kind of token is not switched on for this app, or the app forgets devices after each visit. The same as `refused` |
| 403 with `{"error": "deleted"}` | This person was deleted, and the token is from before that. Never send it again. A token from a new sign-in works |
| 403 with anything else | From an older server. The same as `refused` |
| 401 | The app key is wrong or switched off. Keep the token and wait a day |
| 409 | This visitor is already somebody else, or was deleted. Start a new visitor and send it again |
| 422 | An ID is missing, or the app has no such platform. A mistake in the library |
| 429, 503 | Wait for the seconds in `Retry-After`, then send again. 503 also comes while the server reads a new key of the login service, usually for less than a minute. If the token expires while waiting, ask the app for a fresh one |

The body of a request may have up to 16 KB.

After a sign-out an app starts a new visitor and keeps its install. Otherwise two people on one computer become one.

## Say what somebody allows

`POST /v1/consent`, header `x-app-key: app_...`. Send it after each choice, a yes and a no. Without this request a no stays on the device.

```json
{ "install": "7c9e…", "visitor": "1b4e…", "platform": "web", "sent_at": 1766300000000,
  "choices": [{ "purpose": "analytics", "agreed": false, "at": 1766299990000 }] }
```

| Field | Meaning |
| --- | --- |
| `visitor` | Only when somebody is signed in and the server has answered 200 to `identify` for this visitor. Without it the choice belongs to the device alone. A visitor the server does not know counts as nobody |
| `sent_at` | The device clock at sending. The server finds the real time of the choice from `sent_at - at`, as with events |
| `choices` | 1 to 10. `purpose` is `analytics` or `promotions` (messages about offers and news). `at` is the device clock at the choice and never changes on a retry |

Sending it again changes nothing, and an older choice never replaces a newer one, so retries may arrive in any order.

**One person, several devices.** A no of somebody who is signed in counts on all their devices, in this app. A yes counts only on the device where it was said. It wins there over a no from another device only if that person said it after the no, while signed in there. A choice from before sign-in belongs to the device; a no becomes the no of the person who signs in there.

| Answer | Meaning |
| --- | --- |
| 200 with `{"install": "...", "refused_purposes": ["analytics"]}` | Saved. `install` is the one that was sent, otherwise the answer is not from Dwell. `refused_purposes` lists what is refused on this device now, here or by the person elsewhere. Often empty |
| 401 | The app key is wrong or switched off. Keep it and wait a day |
| 422 | A field is wrong, or the app has no such platform. A mistake in the library |
| 429, 503 | Wait for the seconds in `Retry-After`, then send the same again. 503 also comes while PostgreSQL is down |

The body may have up to 8 KB.

### How a device learns of a no from elsewhere

There is no request to ask for it. It is in three answers that come anyway:

1. `identify` answers with `refused_purposes`, so a device knows it right after a sign-in.
2. `consent` answers with `refused_purposes`.
3. The receipt of a batch has `refused_visitors`, for a no that was said later on another device.

What an app does when `analytics` is in 1 or 2, or when its present visitor is in 3: it treats this like a no on this device, stops recording and deletes the waiting events. It does not send that as a choice, because nobody said it here. The app may ask again; a yes is then sent with the `visitor` and the present time. A `refused_visitors` that holds only earlier visitors of this device changes nothing.

## Ask for controls

`POST /v1/config`, header `x-app-key: app_...`

```json
{ "install": "7c9e…", "platform": "web", "version": "2.1.0",
  "language": "pt-BR", "system": "windows", "system_version": "10.0.22631",
  "details": { "plan": "pro", "seats": 5 } }
```

| Field | Meaning |
| --- | --- |
| `install`, `platform`, `version` | Needed. A version without numbers, for example `dev`, fits no line about versions |
| `language` | As the system gives it. `pt_BR` is the same as `pt-BR` |
| `system` | `windows`, `macos`, `linux`, `android`, `ios` or `chromeos` |
| `system_version` | Numbers and dots |
| `details` | What the app knows itself, up to 100. Text, numbers, `true` and `false`. Dwell uses them for this answer and never stores them |

Everything that is not needed may be missing. A line that asks for something the app did not send does not fit.

The answer is `{"values": {"pdf_export": true}}` with final values. The rules stay on the server. A change in the admin app arrives here within about 10 seconds.

| Answer | Meaning |
| --- | --- |
| 200 | All values for this install. A control that is missing has no value: use the one built into the app, also when an older answer had one |
| 304 | Nothing changed since the answer whose `ETag` was sent in `If-None-Match`. Keep the saved values |
| 401 | The app key is wrong or switched off. Keep the saved values and wait a day |
| 422 | A field is wrong, or there are too many details. A mistake in the library |
| 429, 503 | Wait for the seconds in `Retry-After`, then ask again. Without it, wait longer after each try |

What an app does:

- It starts with the saved values, else with the built-in ones, and never waits for an answer.
- It asks at each start and every 15 minutes while it is in use. It asks again when the language or a detail changed.
- It saves an answer whole, together with its `ETag`. An answer that is broken or cut off changes nothing.
- It uses the built-in value when a value has another type than the app expects.
- It takes over new values at a quiet moment, for example the next start. A screen should not change while somebody uses it.
- Values are public, so never put a secret there.

## Send feedback

`POST /v1/feedback`, header `x-app-key: app_...`

```json
{ "id": "0192…", "install": "7c9e…", "platform": "web", "version": "2.1.0",
  "kind": "problem", "score": null, "message": "The export stops at page 12.",
  "system": "windows", "system_version": "10.0.22631", "device": "", "language": "de-DE" }
```

`kind` is `problem`, `idea`, `rating` or `other`. A rating needs a `score` from 1 to 5 and may have no message; the others need a message of at most 5,000 characters. `system`, `system_version`, `device` (the phone model or the browser) and `language` are optional. Set them when the feedback is written. Dwell keeps the first 100 characters of each, and drops `device` for an app that forgets devices after each visit. A server before 0.1.0-alpha.3 ignores them. Only the answer 200 with `{"id": "..."}` of this feedback means it is saved. `id` never changes on a retry, so sending twice saves it once. 422 means it will never be valid. 429 and 503 mean the same as for events.

## Export and delete people, from the company's backend

`GET` and `DELETE /v1/people?user=<ID>`, header `authorization: Bearer secret_...`

The secret key belongs to one app and is made in its settings. It opens the data of every user of the app, so it never goes into an app or a website. The app key does not work here, and browsers of other websites cannot send it (no CORS). `user` is the ID that `sub` has in the token for sign-ins, URL-encoded, so every sign is possible.

| Request | Answer |
| --- | --- |
| `GET` | 200 with JSON: `visitor`, `user`, `events`, `devices`, `feedback`, `consent`, `refused_everywhere`. 404: Dwell does not know this user |
| `DELETE` | 204, also when Dwell does not know this user. Safe to repeat. Reports stop showing the person at once, or as soon as ClickHouse is back, and the data leaves the disk in the next nightly run |
| Both | 400: no user ID, or longer than 200 characters. 401: the key is wrong or switched off. 429, 503: wait for the seconds in `Retry-After`, then send again |

After a deletion, events of that person that arrive late are refused for 90 days, and so is an old sign-in. The same user can sign up again: it needs a token made after the deletion. **Put `iat` into tokens that your backend signs.** Without it a token is taken as new if it has an `exp`, and refused after a deletion if it has neither.

A person who uses several apps of the company has to be deleted in each, with the key of each.
