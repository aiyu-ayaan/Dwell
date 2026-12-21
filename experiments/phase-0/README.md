# Phase 0 experiments

Throwaway code. It answers questions and is not the start of the product. Results: [09-phase-0-results.md](../../development/docs/09-phase-0-results.md).

Needs Docker, Rust, Python 3, about 45 GB of free disk and 16 GB of free memory. On NTFS, set `CARGO_TARGET_DIR` to a folder on a Linux disk.

## Folders

| Folder | Holds |
| --- | --- |
| `src/` | Shared code: `event.rs` is what a device sends, `queue.rs` keeps it on the device |
| `src/bin/server/` | Test server: `intake.rs`, `writer.rs` to ClickHouse, `answers.rs` to PostgreSQL |
| `src/bin/devices/` | Simulated devices: normal use, a rush after an outage, and a broken network |
| `tests/` | Tests of the queue |
| `scripts/` | The experiments, one script each |
| `sql/clickhouse/`, `sql/postgres/` | Tables, test data and reports of each database |

## Run

```sh
export CARGO_TARGET_DIR=/var/tmp/dwell-phase0-target
cargo test && cargo build --release
docker compose up -d
docker compose exec -T clickhouse clickhouse-client -d dwell --multiquery < sql/clickhouse/schema.sql
docker compose exec -T postgres psql -U postgres -d dwell -c 'CREATE TABLE answers (id bigserial primary key, body text not null)'
./scripts/load.sh                         # 100 million events, about 15 minutes
python3 scripts/reports.py clickhouse; python3 scripts/reports.py postgres 1
./scripts/late.sh; ./scripts/delete.sh 4243
./scripts/outages.sh none portal lose-receipt server clickhouse valkey
./scripts/herd.sh 20; ./scripts/herd.sh 1
./scripts/outages.sh postgres             # last: a crash empties the UNLOGGED test tables
docker compose down -v                 # deletes all test data
```
