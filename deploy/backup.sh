#!/usr/bin/env bash
# Saves PostgreSQL completely and of ClickHouse what is new. Run it once a day, see "Backups" in README.md.
#   ./deploy/backup.sh          for docker-compose.local.yml: COMPOSE_FILE=docker-compose.local.yml ./deploy/backup.sh
#
# <first backup of the week>/<backup>/   postgres.dump, clickhouse/, and "complete": the checksums, written last
# deletions.jsonl                        who was deleted. A restore deletes them again
#
# ClickHouse saves only what the complete backup before it does not have, so a backup needs all earlier ones in its week.
# A new week starts with everything, and a week is deleted only as a whole. So no backup loses what it is based on.
set -euo pipefail
cd "$(dirname "$0")/.."
fail() { echo "FAILED: $1" >&2; exit 1; }
dc() { docker compose --progress quiet "$@"; }
box() { dc exec -T clickhouse bash -euo pipefail -c "cd /backups; umask 077; $1" box "${@:2}"; }
ago() { date -u -d "$1 ago" +%Y%m%dT%H%M%SZ; }
exec 9<deploy/backup.sh; flock -n 9 || fail "another backup or a restore is running"

days=$(dc config --environment | sed -n 's/^DWELL_BACKUP_DAYS=//p'); days=${days:-30}
# Not more: the server keeps the record of a deletion for 90 days, and an older backup would bring people back.
[[ $days =~ ^[0-9]{2}$ ]] && ((10#$days >= 14 && 10#$days <= 80)) || fail "DWELL_BACKUP_DAYS is $days. It must be from 14 to 80"
box 'mountpoint -q . && chmod 700 .' || fail "ClickHouse has no folder for backups. Is it running? After an update: docker compose up -d --wait"
box '[ ! -e restore-pending.jsonl ]' || fail "a restore did not finish. Run restore.sh again first"

# First, so that a server without this command makes no backup that would bring deleted people back.
dc run --rm -T --no-deps migrate deletions list </dev/null | box 'cat > deletions.jsonl.part; sync; mv deletions.jsonl.part deletions.jsonl' || fail "the list of deletions could not be saved"

now=$(ago "0 days")
last=$(box 'find 20* -mindepth 2 -maxdepth 2 -name complete 2>/dev/null | sort | tail -1' || true); last=${last%/complete}
[[ $now > ${last#*/} ]] || fail "the last backup is from ${last#*/}, later than now. Is the clock right?"
week=${last%/*}; base=" SETTINGS base_backup = Disk('backups', '$last/clickhouse')"; what="new since ${last#*/}"
# Half a day less than a week, because a daily job does not start at the same second.
[[ $week > $(ago "156 hours") ]] || { week=$now; base=; what="everything"; }
set=$week/$now

trap '[ "${done:-}" ] || { box "rm -rf \"\$1\"; rmdir \"\${1%/*}\" 2>/dev/null || true" "$set" || true; echo "FAILED: no new backup. The older ones are untouched" >&2; }' EXIT
box 'mkdir -p "$1"; chown clickhouse: "${1%/*}" "$1"' "$set"
# ClickHouse first: an app added in between is then only in PostgreSQL, and no events wait for the next app with its number.
box 'clickhouse-client -q "$1" | grep BACKUP_CREATED >/dev/null' "BACKUP DATABASE dwell TO Disk('backups', '$set/clickhouse')$base"
dc exec -T postgres sh -euc 'umask 077; pg_dump -U dwell -d dwell -Fc -f "/backups/$1/postgres.dump"' sh "$set"
box 'cd "$1"; chmod -R go= .; find . -type f ! -name "complete*" -print0 | xargs -0 sha256sum > complete.part; sync; mv complete.part complete; sync' "$set"
done=1

# Only now, with a good new one, old ones go. A week gets another name first: half deleted, it must not look whole.
box 'for week in 20*T*Z; do
  for set in "$week"/20*T*Z; do [ -e "$set/complete" ] || rm -rf "$set"; done
  [[ ! $week < $1 ]] || mv "$week" "gone-$week"
done; rm -rf gone-20*' "$(ago "$((10#$days)) days")"
box 'echo "ok: backup $1, $2, $(du -sh "$1" | cut -f1). $(ls -d 20*/20*/complete | wc -l) are kept, $(du -sh . | cut -f1)"' "$set" "$what"
