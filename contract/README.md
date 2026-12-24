# API contract

MIT. The format between apps and the server, used by the server and the SDKs. The Rust types in `src/lib.rs` are the source. `cases.json` holds the test cases that every library runs.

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
| 200 with `{"batch": "...", "accepted": 1, "refused": []}` | Saved. Delete the events of this batch. `refused` lists event IDs that will never be valid; delete and count them too |
| 200 without a receipt for this batch | Not from Dwell. Keep everything |
| 401 | Unknown or revoked key. A new key works after about 10 seconds |
| 400, 422 | The batch does not have this format. A mistake in the library |
| 413 | More than 1 MB or 1,000 events. Split the batch |
| 429, 503 | Wait for the seconds in `Retry-After`, then send again |

An event is refused when its name is empty or longer than 100 characters, its version is longer than 50, its properties are larger than 8 KB, or it is older than 90 days.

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
| 200 with `{"visitor": "..."}` | Linked. Sending it again changes nothing. Events from before count too |
| 403 with `{"error": "expired"}` | The token was too old when it arrived. Ask the app for a fresh one at once and send that |
| 403 with `{"error": "refused"}` | The token is wrong: another service, another client ID, a wrong signature, not valid yet, or no `sub`. Never send it again. A new token helps only at the next sign-in or start |
| 403 with `{"error": "off"}` | This kind of token is not switched on for this app. The same as `refused` |
| 403 with anything else | From an older server. The same as `refused` |
| 401 | The app key is wrong or switched off. Keep the token and wait a day |
| 409 | This visitor is already somebody else. Start a new visitor and send it again |
| 422 | An ID is missing, or the app has no such platform. A mistake in the library |
| 429, 503 | Wait for the seconds in `Retry-After`, then send again. 503 also comes while the server reads a new key of the login service, usually for less than a minute. If the token expires while waiting, ask the app for a fresh one |

The body of a request may have up to 16 KB.

After a sign-out an app starts a new visitor and keeps its install. Otherwise two people on one computer become one.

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
  "kind": "problem", "score": null, "message": "The export stops at page 12." }
```

`kind` is `problem`, `idea`, `rating` or `other`. A rating needs a `score` from 1 to 5 and may have no message; the others need a message of at most 5,000 characters. Only the answer 200 with `{"id": "..."}` of this feedback means it is saved. `id` never changes on a retry, so sending twice saves it once. 422 means it will never be valid. 429 and 503 mean the same as for events.
