# Phase 0 results: storage and offline delivery

Date: 2026-12-21. The test code was removed when phase 1 started; it is in [git history](https://github.com/aiyu-ayaan/Dwell/tree/35370d2/experiments/phase-0). The other phase 0 tasks are not done, see [TODO](../TODO.md).

## Answers

1. **ClickHouse stays.** PostgreSQL alone missed the limit of one second on every report except a single person's history.
2. **Outages lost nothing, with one exception:** a crash of Valkey in the planned saving mode. The mode is changed.
3. **Four parts of the plan were wrong or incomplete.** They are listed below and corrected in the documents.

## Setup

- Laptop, Intel i5-10200H (4 cores, 8 threads), 31 GB memory, NVMe disk. All programs shared this machine.
- ClickHouse 26.12, PostgreSQL 18, Valkey 9.2, in Docker. ClickHouse and PostgreSQL had 8 GB each.
- 99,950,472 generated events over 90 days: 200,000 people, three platforms, 60% signed in. Both databases held the same rows.

## Reports

Seconds, best run. Retention, active people, properties and daily counts gave identical answers in both.

| Report | ClickHouse | ClickHouse, 1,000 events/s arriving | PostgreSQL |
| --- | --- | --- | --- |
| Retention across platforms, daily table | 0.42 | 0.43 | 10.5, tuned 4.8 |
| Active people per day, daily table | 0.27 | 0.28 | 8.2, tuned 2.6 |
| Retention, raw events | 3.9 | 4.4 | 63 |
| Funnel across platforms, 30 days | 0.58 | 0.68 | 80 |
| One event by property, 30 days | 0.13 | 0.18 | 10.6 |
| Events per day | 0.37 | 0.47 | 25 |
| One person, last 100 events | 0.29 | 0.30 | **0.03** |
| Size on disk | 3.4 GB | | 29 GB, of which 12 GB indexes |

"Tuned" means small integer IDs and a daily table made for the report. The raw reports and the funnel were not tuned for PostgreSQL and ran once, so a specialist could improve them.

PostgreSQL needed 0.8 s of every second to store 1,000 events and update its daily table while reports ran.

### Less memory for ClickHouse

Default settings, no tuning.

| Report | 8 GB | 4 GB | 2 GB |
| --- | --- | --- | --- |
| Retention, daily table | 0.42 | 0.44 | 1.5 |
| Funnel | 0.58 | 0.81 | 2.5 |
| Retention, raw events | 3.9 | 4.8 | 19 |

**4 GB is enough for ClickHouse at this size.** Four sorted exports of a whole month at once did fail with 8 GB, so large exports must work day by day.

## Outages

200 devices created 1,000 events a second for 15 seconds. The fault lasted about 7 seconds. Waiting times were 50 times shorter than planned.

| Fault | Created | Lost | Stored twice, not yet merged | Counted correctly |
| --- | --- | --- | --- | --- |
| None | 14,980 | 0 | 0 | Yes |
| Login page answers "200 OK", 1,137 times | 14,976 | 0 | 0 | Yes |
| Receipts lost after saving | 14,969 | 0 | 500 | Yes |
| Server killed | 14,989 | 0 | 0 | Yes |
| ClickHouse killed | 14,987 | 0 | 0 | Yes |
| PostgreSQL killed | 14,979 | 0 | 0 | Yes. Answers got 503, as planned |
| Valkey killed, saving every second, 4 times | 14,673 to 14,985 | **46** in one of four | 0 to 40 | |
| Valkey killed, saving always, 3 times | 14,813 to 14,971 | 0 | 0 to 128 | Yes |

The device queue also survived a crash at every possible byte of a write, and a full queue reported the exact number it dropped.

## 100,000 devices return at once

Each had 20 events waiting, so 2 million events.

| Return within | Valkey saves | Limit on active requests | Result |
| --- | --- | --- | --- |
| 20 s | Every second | None | All stored in 20 s |
| 1 s | Every second | None | **Not finished after 35 s.** Requests outlasted the 5 s timeout and were sent again and again |
| 1 s | Every second | 1,000 | All stored in 17 s |
| 20 s | Always | 1,000 | All stored in 37 s, about 54,000 events a second |
| 1 s | Always | 1,000 | Not finished after 60 s. Unsent events stay on the devices |

## Deleting and late events

- One person with 224 events: hidden after 0.9 s, gone from the files in use after another 17 s, because every file is rewritten. ClickHouse deletes the old files some minutes later.
- The daily table still held 7 rows of that person.
- 200,000 events spread over 90 days arrived in 0.4 s. Sent again, they counted once.

## Corrections to the plan

| Plan | What the test showed | Now |
| --- | --- | --- |
| Valkey saves every second. Loss only at a power failure | A crash of Valkey alone lost 46 confirmed events | Valkey saves always. Still far above the peak of 5,800 events a second estimated for a million daily users |
| Reports ignore repeated events | Costs 4 s instead of 0.4 s | A nightly job merges each changed month into one part, 1 to 35 s each. Then 0.37 s, also with 50,000 fresh events |
| Daily table for fast reports | Repeats are counted twice in it, and deleting a person skips it | Use it for people and retention, never for numbers of events. Deletion includes it |
| 503 when the queue is full | Too late. The server drowns in open requests first | Also a limit on active requests, refused before the body is read |

Deletion requests are collected and removed from the files once a day.

## Not tested

- A power failure. Killing a program does not lose what the operating system still holds.
- Real devices. The queue was tested in the Rust prototype only, not in a browser or on Android.
- An outage of a full day. The test was short, with shorter waiting times.
- Several projects of different size, and more than one report at the same time.
- Longer use. Every test ran for minutes.
- "Always" lost nothing in three kills, and saving every second lost events in one of four. That is too few to give a rate.
