# Storage

Status: chosen on 2026-12-21, to be confirmed by the phase 0 test. This replaces the earlier plan of SQLite and DuckDB. Sources were read the same day. No speed was measured by us.

## Choice

| Store | Holds | Why |
| --- | --- | --- |
| **PostgreSQL** | Team, projects, config, surveys and answers, users, links between IDs, consent, connections, audit log | Must be exact, changes often, small |
| **ClickHouse** | Events, sessions, imported metrics | Only grows, and reports read millions of rows |
| **Valkey** | Queue of new events, config cache, live counts, request limits | Fast, and safe to lose apart from the queue |

MongoDB is not used.

OpenPanel's self-hosted setup uses the same three kinds of store, plus Redpanda as a queue ([compose file](https://github.com/Openpanel-dev/openpanel/blob/main/self-hosting/docker-compose.template.yml)). PostHog keeps people in PostgreSQL and copies them to its warehouse for some queries ([PostHog](https://posthog.com/docs/how-posthog-works/ingestion-pipeline)).

## How much load is it?

Assumptions: 50 events per active user per day, sent about 20 at a time; config read 5 times a day; peak is 10 times the average. Replace them with real numbers after phase 1.

| Active users per day | Events per day | Events per second, average / peak | Requests per second, average / peak | Events per month |
| --- | --- | --- | --- | --- |
| 10,000 | 500,000 | 6 / 60 | 1 / 9 | 15 million |
| 100,000 | 5 million | 58 / 580 | 9 / 90 | 150 million |
| 1 million | 50 million | 580 / 5,800 | 87 / 870 | 1.5 billion |

**Writes are not the hard part,** because SDKs send events in batches. The hard part is a retention report that reads months of events while new ones arrive. That is why events need their own store.

## Why each one

**PostgreSQL alone is not enough for events.** PostHog started that way and moved to ClickHouse. It reported trouble beyond roughly 10,000 monthly active users ([PostHog, 2021](https://posthog.com/blog/clickhouse-announcement), read as a search extract). PostgreSQL has improved since, so this is a warning and not a limit.

**ClickHouse** is built for this kind of report. It has three costs:

- **It wants batches** of at least 1,000 rows ([ClickHouse](https://clickhouse.com/docs/best-practices/selecting-an-insert-strategy)). The queue provides them.
- **Memory.** 32 GB or more is recommended. As little as 2 GB can work with tuning, at a low intake rate ([ClickHouse](https://clickhouse.com/docs/operations/tips)).
- **Deleting is slow.** A delete hides rows first, and removes them from disk at some later time ([ClickHouse](https://clickhouse.com/docs/sql-reference/statements/delete)). See below.

**Valkey, not Redis.** A queue and cache are needed. Valkey takes the job Kafka or Redpanda has in larger products, with one light program. Valkey continues the open-source Redis under a BSD licence ([Valkey](https://github.com/valkey-io/valkey/blob/unstable/COPYING)). Current Redis offers RSALv2, SSPLv1 or AGPLv3 ([Redis](https://redis.io/legal/licenses/)). Dwell uses only commands both have, so a company may run either.

**Not MongoDB.** Its strength is documents without a fixed shape. PostgreSQL stores those as JSONB, and ClickHouse is better at the reports. Its time-series collections also restrict updates ([MongoDB](https://www.mongodb.com/docs/manual/core/timeseries/timeseries-limitations/)). A fourth database would add backups, upgrades and failures, and no ability Dwell lacks. Its server licence, SSPL, is another cost for an open-source product.

## Path of an event

```text
SDK batch ─► Rust server ─► Valkey stream ─► writer ─► ClickHouse
             check key,     saved to disk    groups      │
             schema, limits every second     1,000+      │
             then answer "accepted"          rows        ▼
                                                      reports
PostgreSQL ── links between IDs ── copied ───────────►  │
```

1. The server checks a batch, puts it in the queue and answers. ClickHouse can restart without losing events.
2. The writer sends large groups. It removes a group from the queue only after ClickHouse has confirmed it.
3. If the queue is full, the server answers "try later", and SDKs keep the events on the device.

**Possible loss:** with saving every second, a power failure can lose about one second of accepted events ([Redis](https://redis.io/docs/latest/operate/oss_and_stack/management/persistence/)). That is acceptable for analytics. Survey answers, consent and deletions go straight to PostgreSQL and never through the queue.

**Sending twice:** a retry can store an event twice. ClickHouse's `ReplacingMergeTree` removes copies later but does not guarantee it ([ClickHouse](https://clickhouse.com/docs/engines/table-engines/mergetree-family/replacingmergetree)), so reports must also ignore repeated event IDs. The cost of this is part of the phase 0 test.

## Path of a config read

Config is read far more often than it changes.

1. The server keeps each project's rules in memory and applies them there. No database is asked in the normal case.
2. A change is saved in PostgreSQL, then Valkey tells every server to reload.
3. If an app already has the current version, the server answers "not changed" without a body.
4. If Valkey is down, servers read PostgreSQL on a timer.

## Fast reports

- Events are sorted by project, event name and time, and split by month. The month comes from the original device time, never the corrected one, so two copies always meet. Impossible dates go to one separate part.
- Daily totals per platform and version are calculated as events arrive, so Overview does not read raw events.
- Totals of unique people cannot be added up across days or platforms. They are counted from people, never by summing totals.
- Links between IDs are copied to ClickHouse, so a sign-in changes a report without rewriting events. See [05-cross-platform.md](05-cross-platform.md).
- Events up to 90 days old are accepted, and the affected days are recalculated.

## Deleting a person

1. PostgreSQL deletes the user, links, answers and consent at once, and keeps a record that a deletion is due.
2. ClickHouse hides the events, then a daily job forces their removal from disk.
3. The job checks that nothing remains and closes the record. Overdue deletions show on Settings.
4. Old backups expire on a fixed schedule. After a restore, due deletions run again.

Raw events also expire after a period the company chooses. Dropping a whole month is cheap.

## Backups

- **PostgreSQL:** the important one. Losing it loses config, people and links.
- **ClickHouse:** daily, only what is new.
- **Valkey:** none. It holds seconds of data.

## What it costs

Dwell is now four programs instead of one, so "one file to deploy" is no longer an advantage over OpenPanel. The answer is a single Docker Compose file, safe defaults and tuned ClickHouse settings for small servers. The smallest server that works well is unknown until phase 0.

**Growing:** more Rust servers first, then ClickHouse on its own machine, then copies of ClickHouse. No change in design is needed for the first two.

## Test before relying on it

On one machine, with 100 million generated events from three platforms:

- Retention over 90 days across platforms, with links between IDs, while 1,000 events per second arrive
- The same in PostgreSQL alone, as a comparison
- The cost of ignoring repeated events
- Events that arrive up to 90 days late
- Memory of ClickHouse with small-server settings
- Stopping each store in turn, and counting lost and repeated events
- Deleting one person, and the time until nothing is left on disk

**Change the choice if** PostgreSQL alone answers these reports in under a second, because three stores would then not be worth their cost.
