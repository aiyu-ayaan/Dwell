#!/usr/bin/env bash
# 200,000 events spread over the last 90 days arrive at once, and then the same ones again.
set -euo pipefail
cd "$(dirname "$0")/.."
CH() { docker compose exec -T clickhouse clickhouse-client -d dwell "$@"; }
Q="INSERT INTO events (project,name,ts,corrected,event_id,visitor,platform) SELECT 7,'late', toDateTime64('2026-09-22 00:00:00',3,'UTC') + toIntervalSecond(cityHash64(number)%7776000) AS t, t + toIntervalSecond(rand()%4000000), reinterpretAsUUID(sipHash128(number)), reinterpretAsUUID(sipHash128(number%1000)), 'web' FROM numbers(200000)"
for i in 1 2; do s=$(date +%s.%N); CH -q "$Q"; echo "insert $i: $(echo "$(date +%s.%N) - $s" | bc) s"; done
CH -q "SELECT 'rows', count(), 'different', uniqExact(event_id) FROM events WHERE project=7"
CH -q "SELECT 'with FINAL', count(), 'per-month cleanup possible', uniqExact(event_id, toYYYYMM(ts)) FROM events FINAL WHERE project=7"
