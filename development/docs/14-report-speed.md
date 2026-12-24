# Report speed: where it stands and what comes next

Written on 2026-12-21, measured again on 2026-12-22. Numbers and method: [benchmark](../../docs/benchmark.md). Repeat them with `pnpm bench`.

## Where it stands

With 10 million events of one app (343,000 people, 60 days, a laptop, ClickHouse limited to 4 GB):

| What | Before 2026-12-22 | Now |
| --- | --- | --- |
| The whole dashboard of an app | 6.5 seconds | 2.0 |
| The same within 30 seconds | 0.2 | 0.2 |
| The dashboard, 5 people at once | 13.6 | 2.0 |
| 5 people at once, each with another filter | not measured | 4.8 |
| The dashboard, while 1,000 events arrive each second | not measured | 2.1 |
| All apps together (3 apps, 14 million events) | not measured | 2.5 |

The goal is a dashboard within 2 seconds. On this laptop it is on that line, and not safely under it.

## What makes it work

- **A table of visits** (`visits`, view `person_visits`): one row for each visit instead of one for each event. Time spent, visits, versions and the list of people read it. A repeated event changes nothing in it. See [storage](06-storage.md).
- **What people did is in the table of visits** (`names`). Who did what reads visits instead of events. Each name is one bit of a number, because numbers are put together much faster than lists of names.
- **Time spent** turns each visit into its spans without a break and groups each person and day once. The same read gives the people of each day.
- **Events are counted in 64 parts** chosen by their ID. An event is always in the same part, so the parts add up exactly, and small ones are faster.
- **Custom fields** count people once for each set of fields, not once for each field of each event.
- **The same question at the same time is asked once.** Five people who open one dashboard cost as much as one. The two requests of a dashboard also share two counts this way.
- **An answer that takes over 0.2 seconds is kept for 30 seconds.** Deleting a person or an app drops what was kept.
- **One app is counted once.** "All apps" and that app are the same numbers.
- **Four counts at a time** (`CLICKHOUSE_MAX_READS`), and large ones may use the disk. One count already uses all processor cores: 8 at a time were not faster.
- **ClickHouse does not write diagnostics about itself** ([settings](../../deploy/clickhouse.xml)). Dwell reads none of them, they grew without an end, and one of them hung and kept a processor core busy all the time. The list of queries stays for 7 days. It can hold the ID of a person whose page was opened.

## Tried and not used

- Opening each different event detail only once for the list of custom fields: not faster, and six times the memory.
- `FINAL` to count events without copies: more than twice the time.
- One read for people in total and day by day: not faster, and more memory.
- Other limits for threads, block size, compiling and grouping in ClickHouse: no difference that can be told from noise.
- Grouping custom fields by their exact text first: twice as fast here, but every different text needs its own list of people.
- Filling `names` for old events with one row for each visit: 10.7 instead of 6.5 seconds for 10 million events, and twice the memory (785 MB). The migration adds one row for each event.

## Not measured

- Events that come through nginx, intake and the queue while reports run. The benchmark inserts them as the writer does.
- The browser drawing the page.
- More than 14 million events.
- Other products. Nothing was compared.

## Next

The counts of a dashboard keep all processor cores busy, so only less work makes it faster. What is left is mostly looking up and counting 343,000 people. Time spent costs the most, then who did what. A daily summary for them must not give numbers of events, because repeats count twice in it, and unique people are never added up across days.

## Also open from the same work

- The libraries do not send sign-ins yet. Until then an app calls `/v1/identify` itself, or one person on two devices counts twice.
- Reports filtered by the value of a custom field were not measured. Each query of a dashboard then looks for the people in all events of the app, so they cost more than without the filter.
- The new report pages were not looked at signed in on `https://localhost:8443`, or at exactly 1440 pixels wide.
