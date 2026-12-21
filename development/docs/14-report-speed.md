# Report speed: where it stands and what comes next

Written on 2026-12-21, measured again on 2026-12-22. Numbers and method: [benchmark](../../docs/benchmark.md). Repeat them with `pnpm bench`.

## Where it stands

With 10 million events of one app (343,000 people, 60 days, a laptop, ClickHouse limited to 4 GB):

| What | Time |
| --- | --- |
| One report | 0.3 to 1.8 seconds |
| The whole dashboard of an app | 4.0 seconds, or 0.1 when asked again within 30 seconds. It was 6.5 before the changes of 2026-12-22 |
| The dashboard, 5 people at once | 10.9 seconds, before 13.6 |

Our own judgment, not a standard score: speed is medium, 6 of 10. Ten million events is not much for ClickHouse. The goal is a dashboard within 2 seconds.

## What makes it work

- **A table of visits** (`visits`, view `person_visits`): one row for each visit instead of one for each event. Time spent, visits, versions and the list of people read it. A repeated event changes nothing in it. See [storage](06-storage.md).
- **What people did is in the table of visits** (`names`). Who did what, in total and day by day, reads visits instead of events.
- **Time spent** groups each person and day once. Visits are compared for overlapping times only where somebody had several on that day.
- **Events are counted in 64 parts** chosen by their ID. An event is always in the same part, so the parts add up exactly, and small ones are faster.
- **New people and who comes back** come from one read. **Where people stop** reads only the chosen steps.
- **One app is counted once.** "All apps" and that app are the same numbers.
- **Event IDs are counted without looking up the person**, which this number does not need.
- **Eight counts at a time** (`CLICKHOUSE_MAX_READS`), and large ones may use the disk. In a short test of 3 runs, 4 at a time took 7.6 instead of 12.1 seconds for 5 people at once, and 4.4 instead of 3.7 for one person.
- **A count that takes over half a second is kept for 30 seconds.** Deleting a person or an app drops what was kept.

## Tried and not used

- Opening each different event detail only once for the list of custom fields: not faster, and six times the memory.
- `FINAL` to count events without copies: more than twice the time.
- One read for people in total and day by day: not faster, and more memory.

## Not measured

- Events that arrive while reports run.
- Many apps at once.
- The browser drawing the page.
- More than 10 million events.
- Other products. Nothing was compared.

## Next, in this order

1. **Find what still costs the most** with 10 million events. Alone, time spent takes about 1.5 seconds, who did what 0.8, and the list of custom fields 0.6. Together the counts of a dashboard keep all processor cores busy, so only less work makes it faster.
2. **Daily summary tables** for those. This is an idea and has not been measured. They must not give numbers of events, because repeats count twice in them, and unique people are never added up across days.
3. **Run the benchmark while events arrive**, and with several apps.
4. Update [benchmark](../../docs/benchmark.md), its chart and this page.

## Also open from the same work

- The libraries do not send sign-ins yet. Until then an app calls `/v1/identify` itself, or one person on two devices counts twice.
- All reports cannot yet be filtered by the value of a custom field.
- The new report pages were not looked at signed in on `https://localhost:8443`, or at exactly 1440 pixels wide.
