# How fast are the reports?

Measured on 2026-12-22 with `pnpm bench`, on a laptop. Run it on your own computer to get your own numbers.

10 million events in the app, 2 million in each of two more, 342,995 people, 60 days. Intel(R) Core(TM) i5-10200H CPU @ 2.40GHz, 8 threads, 31 GB of memory, ClickHouse limited to 4 GB. Making the events took 30 seconds.

| Report, last 30 days | Typical | Slowest of 5 | Again at once |
| --- | --- | --- | --- |
| Dashboard of an app, everything on it | 2.00 s | 2.07 s | 0.16 s |
| People, visits and time, day by day | 0.92 s | 0.95 s | 0.07 s |
| What people do, who comes back, versions | 1.02 s | 1.05 s | 0.02 s |
| Where people stop | 0.37 s | 0.40 s | 0.00 s |
| One event, day by day | 0.52 s | 0.57 s | 0.08 s |
| One event, split by a custom field | 0.92 s | 1.02 s | 0.06 s |
| Values of a custom field | 0.53 s | 0.57 s | 0.00 s |
| Devices | 1.18 s | 1.25 s | 0.00 s |
| Places | 0.84 s | 0.88 s | 0.00 s |
| List of people | 0.30 s | 0.30 s | 0.01 s |
| Dashboard, 5 people at once | 2.04 s | 2.16 s | 0.08 s |
| Dashboard, 5 people at once with different filters | 4.81 s | 4.89 s | 0.71 s |
| All apps together | 2.46 s | 2.76 s | 0.17 s |
| Dashboard, while 1,000 events arrive each second | 2.11 s | 2.13 s | 0.06 s |

- **Typical** is the middle one of 5 runs. Every run counts from the start, with nothing remembered.
- **Again at once** is one more run directly after. An answer that took more than a fifth of a second is kept for 30 seconds, as long as an open page waits before it asks again. Faster answers are always counted anew.
- The parts of a dashboard appear one by one, each as soon as it is ready. The first line is the time until the last one is there.

## Before and after

10 million events on 2026-12-22, before and after the work on report speed. Typical of 5 runs each, on the same laptop. After it, two more apps were in the database too:

| Report | Before | After |
| --- | --- | --- |
| Dashboard of an app, everything on it | 6.51 s | 2.00 s |
| People, visits and time, day by day | 2.85 s | 0.92 s |
| What people do, who comes back, versions | 1.98 s | 1.02 s |
| Where people stop | 0.73 s | 0.37 s |
| One event, day by day | 0.79 s | 0.52 s |
| One event, split by a custom field | 1.37 s | 0.92 s |
| Values of a custom field | 0.73 s | 0.53 s |
| Devices | 1.60 s | 1.18 s |
| Places | 1.22 s | 0.84 s |
| List of people | 0.48 s | 0.30 s |
| Dashboard, 5 people at once | 13.56 s | 2.04 s |

The answers did not change: 25,375 values of the dashboard and of all apps together were compared with those of the server before. The only differences were the order of names with equal numbers, the order of apps in one list, and the people who are there right now, which changes with the clock. The reports for one event, a custom field, devices, places and the list of people were not changed. They are probably faster because ClickHouse no longer writes diagnostics about itself.

The step before that, on 2026-12-21: 1 million events, before the table of visits and after it:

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

Two more apps get a fifth of the events each. For the last row 1,000 events are added each second, in one insert, as the writer does it. Afterwards the report has to count every one of them. Before the reports start, the benchmark waits until ClickHouse has put its events in order, because nobody gets 14 million at once.

A laptop that is hot or busy is much slower: with one busy browser tab the dashboard took 2.5 instead of 2.0 seconds. Close other programs first.

Not measured: a browser drawing the page, and events that come through nginx, intake and the queue while reports run.
