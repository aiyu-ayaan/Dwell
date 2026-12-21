#!/usr/bin/env bash
# Deletes one person from ClickHouse and checks the files, not only what queries show.
set -euo pipefail
cd "$(dirname "$0")/.."
CH() { docker compose exec -T clickhouse clickhouse-client -d dwell "$@"; }
who=${1:-4243}
w="visitor IN (SELECT visitor FROM links WHERE user_id=$who)"
left() { CH -q "SELECT count() FROM events WHERE $w SETTINGS apply_deleted_mask=$1"; }
echo "before: $(left 1) events"
s=$(date +%s.%N); CH -q "DELETE FROM events WHERE $w"
echo "hidden after $(echo "$(date +%s.%N) - $s" | bc) s: visible $(left 1), still in the files $(left 0)"
s=$(date +%s.%N); CH -q "ALTER TABLE events APPLY DELETED MASK SETTINGS mutations_sync=1"
echo "removed after another $(echo "$(date +%s.%N) - $s" | bc) s: visible $(left 1), in active files $(left 0)"
echo "old files still waiting for cleanup: $(CH -q "SELECT count(), formatReadableSize(sum(bytes_on_disk)) FROM system.parts WHERE NOT active AND table='events'")"
