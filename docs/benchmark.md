# How fast are the reports?

Measured on 2026-12-21 with `pnpm bench`, on a laptop. Run it on your own computer to get your own numbers.

10 million events, 342,995 people, 60 days. Intel(R) Core(TM) i5-10200H CPU @ 2.40GHz, 8 threads, 31 GB of memory, ClickHouse limited to 4 GB. Making the events took 23 seconds.

| Report, last 30 days | Typical | Slowest of 5 | Again at once |
| --- | --- | --- | --- |
| Dashboard of an app, everything on it | 5.01 s | 5.49 s | 1.60 s |
| People, visits and time, day by day | 2.76 s | 2.88 s | 0.66 s |
| What people do, who comes back, versions | 1.84 s | 1.91 s | 0.90 s |
| Where people stop | 0.61 s | 0.64 s | 0.00 s |
| One event, day by day | 0.70 s | 0.80 s | 0.35 s |
| One event, split by a custom field | 1.30 s | 1.43 s | 0.93 s |
| Values of a custom field | 0.68 s | 0.71 s | 0.00 s |
| Devices | 1.66 s | 1.86 s | 0.18 s |
| Places | 1.02 s | 1.10 s | 0.00 s |
| List of people | 0.33 s | 0.38 s | 0.28 s |
| Dashboard, 5 people at once | 11.44 s | 11.87 s | 5.33 s |

- **Typical** is the middle one of 5 runs. Every run counts from the start, with nothing remembered.
- **Again at once** is one more run directly after. An answer that took more than half a second is kept for 30 seconds, as long as an open page waits before it asks again. Faster answers are always counted anew.
- The parts of a dashboard appear one by one, each as soon as it is ready. The first line is the time until the last one is there.

## Before and after

The same benchmark with 1 million events, before the table of visits and after it:

| Report | Before | After |
| --- | --- | --- |
| Dashboard of an app, everything on it | 0.87 s | 0.57 s |
| People, visits and time, day by day | 0.63 s | 0.29 s |
| What people do, who comes back, versions | 0.19 s | 0.19 s |
| Where people stop | 0.10 s | 0.10 s |
| One event, day by day | 0.06 s | 0.06 s |
| One event, split by a custom field | 0.12 s | 0.18 s |
| Values of a custom field | 0.08 s | 0.08 s |
| Devices | 0.13 s | 0.18 s |
| Places | 0.08 s | 0.09 s |
| List of people | 0.17 s | 0.05 s |
| Dashboard, 5 people at once | 4.09 s | 2.64 s |

With 10 million events the version before did not finish: the dashboard answered with an error.

## What it does

`pnpm bench` makes 10 million events, `pnpm bench 1` makes 1 million (up to 100). It needs Docker and Rust.

1. It starts the databases for tests, never those of the product.
2. It adds an app with made-up events: visits of 10 events about 40 seconds apart, in the last 60 days, 20,000 people for each million, on up to three devices. Half of them sign in, so the count of one person on several devices is part of the test.
3. It starts the real admin service, asks for the same reports as the pages, and first checks that the report counts every event.
4. It removes everything it made.

Not measured: many apps at once, events that arrive while reports run, and a browser drawing the page.
