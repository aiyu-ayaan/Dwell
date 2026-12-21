# API contract

MIT. The format between apps and the server, used by the server and the SDKs. The Rust types in `src/lib.rs` are the source.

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

`props` holds custom fields: any JSON object, best with text, numbers, or true and false. They appear in the admin app by themselves, under the name used here, up to 100 characters each. A field should keep one kind of value, because numbers mixed with text have no average. Never send names, email addresses or passwords in a field.

## Ask for controls

`POST /v1/config`, header `x-app-key: app_...`

```json
{ "install": "7c9e…", "platform": "web", "version": "2.1.0" }
```

The answer is `{"values": {"pdf_export": true}}` with final values. The rules stay on the server. A control that is missing in the answer has no value: use the one built into the app. A change in the admin app arrives here within about 10 seconds. An app keeps the last answer and starts without waiting for a new one. Values are public, so never put a secret there.

## Send feedback

`POST /v1/feedback`, header `x-app-key: app_...`

```json
{ "id": "0192…", "install": "7c9e…", "platform": "web", "version": "2.1.0",
  "kind": "problem", "score": null, "message": "The export stops at page 12." }
```

`kind` is `problem`, `idea`, `rating` or `other`. A rating needs a `score` from 1 to 5 and may have no message; the others need a message of at most 5,000 characters. Only the answer 200 with `{"id": "..."}` of this feedback means it is saved. `id` never changes on a retry, so sending twice saves it once. 422 means it will never be valid. 429 and 503 mean the same as for events.
