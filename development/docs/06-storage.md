# Storage

Status: confirmed on 2026-12-21 by the [phase 0 test](09-phase-0-results.md) with 100 million events.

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

In our test, tuned PostgreSQL needed 2.6 to 4.8 s for the smallest reports, where ClickHouse needed 0.3 to 0.4 s.

**ClickHouse** is built for this kind of report. It has three costs:

- **It wants batches** of at least 1,000 rows ([ClickHouse](https://clickhouse.com/docs/best-practices/selecting-an-insert-strategy)). The queue provides them.
- **Memory.** 32 GB or more is recommended. As little as 2 GB can work with tuning, at a low intake rate ([ClickHouse](https://clickhouse.com/docs/operations/tips)). In our test, 4 GB was nearly as fast as 8 GB, and 2 GB was usable.
- **Deleting is slow.** A delete hides rows first, and removes them from disk at some later time ([ClickHouse](https://clickhouse.com/docs/sql-reference/statements/delete)). See below.

**Valkey, not Redis.** A queue and cache are needed. Valkey takes the job Kafka or Redpanda has in larger products, with one light program. Valkey continues the open-source Redis under a BSD licence ([Valkey](https://github.com/valkey-io/valkey/blob/unstable/COPYING)). Current Redis offers RSALv2, SSPLv1 or AGPLv3 ([Redis](https://redis.io/legal/licenses/)). Dwell uses only commands both have, so a company may run either.

**Not MongoDB.** Its strength is documents without a fixed shape. PostgreSQL stores those as JSONB, and ClickHouse is better at the reports. Its time-series collections also restrict updates ([MongoDB](https://www.mongodb.com/docs/manual/core/timeseries/timeseries-limitations/)). A fourth database would add backups, upgrades and failures, and no ability Dwell lacks. Its server licence, SSPL, is another cost for an open-source product.

## Path of an event

```text
SDK batch ─► Rust server ─► Valkey stream ─► writer ─► ClickHouse
             check key,     saved to disk    groups      │
             schema, limits every write      1,000+      │
             then answer "accepted"          rows        ▼
                                                      reports
PostgreSQL ── links between IDs ── copied ───────────►  │
```

1. The server checks a batch, puts it in the queue and answers. ClickHouse can restart without losing events.
2. The writer sends large groups. It removes a group from the queue only after ClickHouse has confirmed it.
3. If more than 1,000 requests are being handled, the server answers "try later" before reading the body. Without this limit, many returning devices stop the server. If Valkey is full or down, the answer is the same after reading it. SDKs keep the events on the device.
4. Several writers can run. What a stopped writer had taken is taken over by another after a minute, so an event can arrive twice, which reports ignore.

**Saving:** Valkey writes to disk before it confirms (`appendfsync always`). The faster mode saves every second and may lose what came after ([Redis](https://redis.io/docs/latest/operate/oss_and_stack/management/persistence/)). In our test it lost 46 confirmed events when Valkey was killed. The safe mode still took about 54,000 events a second. Survey answers, consent and deletions go straight to PostgreSQL and never through the queue.

**Sending twice:** a retry can store an event twice. ClickHouse's `ReplacingMergeTree` removes copies later but does not guarantee it ([ClickHouse](https://clickhouse.com/docs/engines/table-engines/mergetree-family/replacingmergetree)), so reports must also ignore repeated event IDs with `FINAL`. That took 4 s. After a nightly job merges each changed month into one part, it took 0.37 s, with each month handled apart (`do_not_merge_across_partitions_select_final`).

## Tables

Files: [server/migrations](../../server/migrations). Built so far:

| Store | Table | Notes |
| --- | --- | --- |
| PostgreSQL | `app`, `app_platform`, `app_key` | Time zone, detail of the place, shared accounts |
| PostgreSQL | `event` | The list of event names of an app, with a title and a note. `app.events_listed_at` says since when Dwell compares |
| PostgreSQL | `person`, `install`, `visitor` | Filled when somebody signs in |
| PostgreSQL | `consent`, `refusal` | The last choice of each device, and the last no of each person. Keys of two columns keep every link inside one app |
| PostgreSQL | `deletion`, `nightly` | Who was deleted, as hashes only, and when the nightly job last ran |
| PostgreSQL | `team_member`, `audit_entry` | Nothing fills them yet |
| ClickHouse | `events` | Copies of an event share the device time and ID, so they are merged |
| ClickHouse | `links` | A copy of which visitor is which person. It goes through the queue |
| ClickHouse | `person_events`, `person_activity`, `person_visits` | Views of the three others, with the person in place of the visitor. Reports about people read these |
| ClickHouse | `activity` | Who was active on which day. Filled from `events` by ClickHouse |
| ClickHouse | `visits` | One row for each visit: when its events happened, what people did (`names`), and the last version and country. Filled from `events` by ClickHouse. Time spent, visits, versions, who did what and the list of people read this. A repeated event changes nothing in it |

`day` is the corrected time in the app's time zone when the event arrives. A later change of the time zone does not change old days.

## Path of a config read

Config is read far more often than it changes.

1. The server keeps each project's rules in memory and applies them there. No database is asked in the normal case.
2. A change is saved in PostgreSQL. Every server reads the controls again each 10 seconds. Planned: Valkey tells them at once.
3. If an app already has the current values, the server answers 304 without a body. The app sends the `ETag` of its last answer. The tag is made from the values alone, so every copy of the server gives the same.
4. If PostgreSQL is down, servers keep the last controls they read.

## Fast reports

- Events are sorted by project, event name and time, and split by month. The month comes from the original device time, never the corrected one, so two copies always meet. Impossible dates go to one separate part.
- A daily table holds who was active on which platform. It is filled as events arrive and answers active people and retention. It must not give numbers of events, because repeats count twice in it.
- Totals of unique people cannot be added up across days or platforms. They are counted from people, never by summing totals.
- Links between IDs are copied to ClickHouse, so a sign-in changes a report without rewriting events. See [05-cross-platform.md](05-cross-platform.md).
- Events up to 90 days old are accepted, and the affected days are recalculated.

## Deleting a person

Built on 2026-12-25. The same path deletes a whole app.

1. PostgreSQL deletes the user, links, answers and consent at once, and in the same transaction keeps a record that a deletion is due. The record holds only hashes: of each visitor, and of the user ID with `DWELL_SECRET_KEY`.
2. ClickHouse hides the events, the links and the rows in the daily table and the table of visits. If it is down or the service stops, the `writer` does this from the record.
3. When everything that was in the queue at that time has been stored, the `writer` hides once more.
4. For 90 days the intake refuses events of these visitors. It keeps the hashes in memory, so this works while PostgreSQL is down. After that the record goes, and events that old are refused anyway.
5. Once a day, after 02:00 UTC (proposed), one job in the `writer` removes all hidden rows from disk. It rewrites every month of an affected table, so it does not run for each person. Of several writers only one does it, and a missed night is made up at the next start.
6. The job checks the files, hidden rows included, and closes the record when nothing remains. A deletion that is open after two days (proposed) shows on Settings.

The same job merges months that got new events, for [faster reports](#path-of-an-event).

**After a restore** the backup brings deleted people back. `dwell-server deletions list` prints the records, `deletions apply` runs them again. So the list has to be saved apart from the databases and more often than they are ([deploy/README.md](../../deploy/README.md#backups)). A backup older than 90 days can hold people whose record is gone, so backups are kept for 80 days at most.

**Limits.** Feedback carries only the install, so feedback that a deleted person wrote offline and that arrives later is kept. Feedback written by others on the same device is deleted with the person. A new `DWELL_SECRET_KEY` makes the hashes of user IDs useless: old sign-ins of deleted people are then not refused, their events still are.

Raw events also expire after a period the company chooses. Dropping a whole month is cheap.

## Backups

- **PostgreSQL:** the important one. Losing it loses config, people and links.
- **ClickHouse:** daily, only what is new. Each week starts with everything, and a week is deleted as a whole, so no backup loses what it is based on.
- **Valkey:** none. It holds seconds of data.

The owner of the server turns it on with one line for cron. A list of deletions is saved next to the backups, and a restore runs them again. How to use it: [deploy/README.md](../../deploy/README.md#backups).

## What it costs

Dwell is now four programs instead of one, so "one file to deploy" is no longer an advantage over OpenPanel. The answer is one Docker Compose command, safe defaults and tuned ClickHouse settings for small servers. ClickHouse needs about 4 GB of memory for 100 million events. The smallest whole server was not tested.

**Growing:** more Rust servers first, then ClickHouse on its own machine, then copies of ClickHouse. No change in design is needed for the first two.

## Tests

Done in phase 0, with what was not covered: [09-phase-0-results.md](09-phase-0-results.md).
