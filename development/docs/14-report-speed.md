# Report speed: where it stands and what comes next

Written on 2026-12-21. Numbers and method: [benchmark](../../docs/benchmark.md). Repeat them with `pnpm bench`.

## Where it stands

With 10 million events of one app (343,000 people, 60 days, a laptop, ClickHouse limited to 4 GB):

| What | Time |
| --- | --- |
| One report | 0.3 to 1.8 seconds, except people, visits and time: 2.8 seconds |
| The whole dashboard of an app | 5.0 seconds, or 1.6 when asked again within 30 seconds |
| The dashboard, 5 people at once | 11.4 seconds |

Our own judgment, not a standard score: speed is medium, 6 of 10. Ten million events is not much for ClickHouse. The goal is a dashboard within 2 seconds.

## What makes it work

- **A table of visits** (`visits`, view `person_visits`): one row for each visit instead of one for each event. Time spent, visits, versions and the list of people read it. A repeated event changes nothing in it. See [storage](06-storage.md).
- **Time spent** folds each visit into its parts without a break before adding them up.
- **One app is counted once.** "All apps" and that app are the same numbers.
- **Event IDs are counted without looking up the person**, which this number does not need.
- **Two counts at a time**, and large ones may use the disk. All at once ran out of memory.
- **A count that takes over half a second is kept for 30 seconds.** Deleting a person or an app drops what was kept.

## Tried and not used

- Opening each different event detail only once for the list of custom fields: not faster, and six times the memory.

## Not measured

- Events that arrive while reports run.
- Many apps at once.
- The browser drawing the page.
- More than 10 million events.
- Other products. Nothing was compared.

## Next, in this order

1. **Find what still costs the most** with 10 million events. The slowest counts are time spent (about 2.8 seconds) and the list of custom fields, which reads the details of every event (about 1.4 seconds).
2. **Daily summary tables** for those. This is an idea and has not been measured. They must not give numbers of events, because repeats count twice in them, and unique people are never added up across days.
3. **Run the benchmark while events arrive**, and with several apps.
4. Update [benchmark](../../docs/benchmark.md), its chart and this page.

## Also open from the same work

- The libraries do not send sign-ins yet. Until then an app calls `/v1/identify` itself, or one person on two devices counts twice.
- All reports cannot yet be filtered by the value of a custom field.
- The new report pages were not looked at signed in on `https://localhost:8443`, or at exactly 1440 pixels wide.
