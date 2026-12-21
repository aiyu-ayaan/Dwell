# Phase 0 experiments

Throwaway code. It answers questions and is not the start of the product. Results: [09-phase-0-results.md](../../development/docs/09-phase-0-results.md).

Needs Docker, Rust, Python 3, about 45 GB of free disk and 16 GB of free memory. On NTFS, set `CARGO_TARGET_DIR` to a folder on a Linux disk.

```sh
export CARGO_TARGET_DIR=/var/tmp/dwell-phase0-target
cargo test --lib && cargo build --release
docker compose up -d
docker compose exec -T clickhouse clickhouse-client -d dwell --multiquery < sql/clickhouse.sql
docker compose exec -T postgres psql -U postgres -d dwell -c 'CREATE TABLE answers (id bigserial primary key, body text not null)'
./load.sh                                   # 100 million events, about 15 minutes
python3 reports.py clickhouse; python3 reports.py postgres 1
./late.sh; ./delete.sh 4243
./outages.sh none portal lose-receipt server clickhouse valkey
./herd.sh 20; ./herd.sh 1
./outages.sh postgres                       # last: a crash empties the UNLOGGED test tables
docker compose down -v                      # deletes all test data
```
