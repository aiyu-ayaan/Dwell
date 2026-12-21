#!/usr/bin/env bash
# Fills ClickHouse with about 100 million events, then copies the same rows to PostgreSQL.
set -euo pipefail
cd "$(dirname "$0")/.."
CH() { docker compose exec -T clickhouse clickhouse-client -d dwell "$@"; }
PG() { docker compose exec -T postgres psql -U postgres -d dwell -v ON_ERROR_STOP=1 "$@"; }
t=$SECONDS
if [ "${1:-}" != postgres-only ]; then
sed 's/__MAX__/53/' sql/clickhouse/generate.sql > /tmp/dwell-generate.sql
python3 -I - > /tmp/dwell-generate-events.sql <<'P'
import re
s = open('/tmp/dwell-generate.sql').read()
links, events = s.split('INSERT INTO events', 1)
print(links)
for i in range(10): print('INSERT INTO events' + events.replace('__FROM__', str(i * 20000)))
P
CH --multiquery < /tmp/dwell-generate-events.sql
echo "clickhouse load: $((SECONDS - t)) s"
fi
[ "${1:-}" = postgres-only ] && PG -qc "DROP TABLE IF EXISTS events, links, activity CASCADE"
PG -q < sql/postgres/schema.sql
t=$SECONDS
# Day by day: sorting whole months at once needs more memory than ClickHouse is given here.
copy_days() { # every 4th day, so four copies run side by side
  for d in $(seq "$1" 4 89); do
    day=$(date -u -d "2026-09-22 +$d days" +%F)
    CH -q "SELECT project,name,ts,event_id,visitor,platform,version,country,reinterpretAsInt64(session),foreground_ms,props FROM events WHERE project=1 AND toDate(ts)='$day' ORDER BY ts SETTINGS max_threads=2 FORMAT TabSeparated" \
      | PG -qc "COPY events FROM STDIN"
  done
}
pids=()
for n in 0 1 2 3; do copy_days "$n" & pids+=($!); done
for p in "${pids[@]}"; do wait "$p"; done
CH -q "SELECT visitor,user_id FROM links FORMAT TabSeparated" | PG -qc "COPY links FROM STDIN"
echo "postgres copy: $((SECONDS - t)) s"; t=$SECONDS
PG -q < sql/postgres/indexes.sql
echo "postgres indexes and daily table: $((SECONDS - t)) s"
