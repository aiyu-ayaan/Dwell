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
