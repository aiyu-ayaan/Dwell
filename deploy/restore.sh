#!/usr/bin/env bash
# Puts a backup back, then deletes again who was deleted since. See "Backups" in README.md.
#   ./deploy/restore.sh                         shows the backups
#   ./deploy/restore.sh latest                  or the time of one of them
#   ./deploy/restore.sh latest --overwrite      replaces the data that is there
#   ./deploy/restore.sh latest --overwrite --saved-deletions
#       only when the list of deletions cannot be read any more: uses the one saved with the last backup
set -euo pipefail
cd "$(dirname "$0")/.."
fail() { echo "FAILED: $1" >&2; exit 1; }
dc() { docker compose --progress quiet "$@"; }
box() { dc exec -T clickhouse bash -euo pipefail -c "cd /backups; umask 077; $1" box "${@:2}"; }
pg() { dc exec -T postgres psql -v ON_ERROR_STOP=1 -qAt -U dwell -d "$@"; }
ch() { box 'clickhouse-client --max_table_size_to_drop 0 --max_partition_size_to_drop 0 -q "$1"' "$1"; }
exec 9<deploy/backup.sh; flock -n 9 || fail "a backup or another restore is running"

want=${1:-}; overwrite=; saved=; old=
for option in "${@:2}"; do case $option in --overwrite) overwrite=1;; --saved-deletions) saved=1;; --old) old=1;; *) fail "unknown option $option";; esac; done
dc up -d --wait postgres clickhouse valkey
sets=$(box 'for set in 20*/20*/complete; do [ ! -e "$set" ] || echo "${set%/complete}"; done')
[ "$sets" ] || fail "there is no complete backup"
[ "$want" ] || { echo "Complete backups, oldest first:"; sed 's|.*/|  |' <<<"$sets"; exit 0; }
[ "$want" != latest ] || want=$(tail -1 <<<"$sets" | sed 's|.*/||')
set=$(grep -x "[^/]*/$want" <<<"$sets") || fail "there is no complete backup $want"
[[ ${want:0:8} > $(date -u -d "85 days ago" +%Y%m%d) ]] || [ "$old" ] || fail "backup $want is old. The server keeps the records of deletions for 90 days, so deleted people may come back. To restore it all the same: --old"

# Before anything is replaced: it and every earlier one in its week, which it is based on, are as they were written.
echo "checking backup $want"
box 'week=${1%/*}; [ -e "$week/$week/complete" ] || { echo "the first backup of its week is missing" >&2; exit 1; }
for set in "$week"/20*; do [[ -e $set/complete && ! $set > $1 ]] || continue; (cd "$set"; sha256sum -c complete | { grep -v ": OK$" >&2 || true; }); done' "$set" || fail "backup $want is damaged. Nothing was changed. Try an earlier one"

data=$(pg dwell -c "SELECT to_regclass('public.app') IS NOT NULL AND to_regclass('public.team_member') IS NOT NULL" || echo unknown)
[ "$data" != t ] || data=$(pg dwell -c "SELECT EXISTS (SELECT FROM app) OR EXISTS (SELECT FROM team_member)" || echo unknown)
rows=$(ch "SELECT count() FROM system.tables WHERE database = 'dwell' AND name <> 'migrations' AND total_rows > 0" || echo unknown)
[ "$overwrite" ] || [ "$data $rows" = "f 0" ] || fail "this Dwell has data. To replace it with the backup of $want: ./deploy/restore.sh $want --overwrite"

# Nobody writes or reads until the deletions ran again.
dc stop nginx intake admin writer
if [ "$data" = t ] && [ ! "$saved" ]; then
  dc run --rm -T --no-deps migrate deletions list </dev/null | box 'cat > now.jsonl.part' ||
    { dc up -d --wait || true; fail "the list of deletions could not be read. Nothing was replaced. If it is lost: --saved-deletions"; }
else
  [ "$data" = f ] || echo "WARNING: deletions since the last backup are not known and will be undone"
  box '[ -e deletions.jsonl ] || [ -e restore-pending.jsonl ]' || fail "deletions.jsonl is missing next to the backups, so deleted people would come back. If nobody was deleted, make an empty one"
  box 'rm -f now.jsonl.part'
fi
# Everything that is known, also from a restore that did not finish. While this file is there, no backup runs.
box 'for list in restore-pending.jsonl deletions.jsonl now.jsonl.part; do [ ! -e "$list" ] || cat "$list"; done | sort -u > pending.part; sync; mv pending.part restore-pending.jsonl; rm -f now.jsonl.part'
trap '[ "${done:-}" ] || echo "FAILED: the restore did not finish. The services are stopped, and the backups are untouched. Run it again with --overwrite" >&2' EXIT

echo "restoring PostgreSQL"
pg postgres -c "DROP DATABASE IF EXISTS dwell_restored WITH (FORCE)" -c "CREATE DATABASE dwell_restored"
dc exec -T postgres pg_restore -U dwell -d dwell_restored --exit-on-error "/backups/$set/postgres.dump"
pg postgres -c "DROP DATABASE IF EXISTS dwell WITH (FORCE)" -c "ALTER DATABASE dwell_restored RENAME TO dwell"
echo "restoring ClickHouse"
ch "DROP DATABASE IF EXISTS dwell SYNC"
ch "RESTORE DATABASE dwell FROM Disk('backups', '$set/clickhouse')" | grep RESTORED >/dev/null
echo "updating the tables, then deleting again"
dc run --rm -T --no-deps migrate </dev/null
box 'cat restore-pending.jsonl' | dc run --rm -T --no-deps migrate deletions apply
dc run --rm -T --no-deps migrate deletions list </dev/null | box 'cat > deletions.jsonl.part; sync; mv deletions.jsonl.part deletions.jsonl'
box 'rm restore-pending.jsonl'
done=1
dc up -d --wait
echo "ok: backup $want is restored"
