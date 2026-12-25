#!/usr/bin/env bash
# Checks backup.sh and restore.sh by destroying an installation and restoring it. Takes a few minutes.
#   docker build -t dwell-server:local -f server/Dockerfile . && ./deploy/test-backup.sh [image]
# It makes an installation of its own, with its own name, folder, ports and data, and removes only that.
set -euo pipefail
cd "$(dirname "$0")/.."
image=${1:-dwell-server:local}
unset ${!DWELL_@} ${!COMPOSE_@} ${!POSTGRES_@} ${!CLICKHOUSE_@}
export COMPOSE_PROJECT_NAME=dwell-backup-test-$$
folder=$(mktemp -d)
fail() { echo "FAILED: $1" >&2; exit 1; }
dc() { docker compose --progress quiet "$@"; }
pg() { dc exec -T postgres psql -v ON_ERROR_STOP=1 -qAt -U dwell -d dwell "$@" </dev/null; }
ch() { dc exec -T clickhouse clickhouse-client -d dwell -q "$1" </dev/null; }
box() { dc exec -T clickhouse bash -euo pipefail -c "cd /backups; $1" </dev/null; }
clean() {
  cd "$folder"
  box 'rm -rf ./*' || true # they belong to ClickHouse, so they go from inside
  dc down -v --remove-orphans --timeout 1 || true
  cd /; rm -rf "$folder"
}
trap clean EXIT

cp -R --parents docker-compose.yml deploy "$folder"; cd "$folder"
mkdir -p server/data; rm -rf deploy/certs; ./deploy/make-cert.sh >/dev/null
port=$((20000 + $$ % 10000))
cat > .env <<ENV
POSTGRES_PASSWORD=$(openssl rand -hex 24)
CLICKHOUSE_PASSWORD=$(openssl rand -hex 24)
DWELL_SECRET_KEY=$(openssl rand -base64 32)
DWELL_IMAGE=$image
DWELL_LISTEN=127.0.0.1:$port
DWELL_LISTEN_HTTP=127.0.0.1:$((port + 10000))
INTAKE_COPIES=1
CLICKHOUSE_MEMORY=2g
QUEUE_MEMORY=64mb
ENV

# Every row of every table, and the tables themselves. The order inside a list of a visit has no meaning and may change.
contents() {
  local table columns
  for table in $(pg -c "SELECT relname FROM pg_class WHERE relnamespace = 'public'::regnamespace AND relkind = 'r' ORDER BY 1"); do
    pg -c "SELECT 'postgres', '$table', count(*), md5(string_agg(t::text, chr(10) ORDER BY t::text)) FROM $table t"
  done
  pg -c "SELECT 'sequence', sequencename, last_value FROM pg_sequences ORDER BY 2"
  for table in $(ch "SELECT name FROM system.tables WHERE database = 'dwell' AND engine NOT LIKE '%View' ORDER BY 1"); do
    columns='*'; [ "$table" != visits ] || columns='* REPLACE (arraySort(at) AS at, arraySort(names) AS names)'
    echo "clickhouse $table $(ch "SELECT count(), sum(cityHash64(*)) FROM (SELECT $columns FROM $table) SETTINGS final = 1")"
  done
  ch "SELECT 'table', name, cityHash64(create_table_query) FROM system.tables WHERE database = 'dwell' ORDER BY name"
}
same() { diff "$1" "$2" || fail "$3"; echo "ok: $3"; }
# more <number>: an app with 20,000 events in 2,000 visits, and rows with the types that are easy to get wrong
more() {
  local app; app=$(dc run --rm -T migrate create-app "App $1 'ü 中" web,desktop </dev/null); app=${app#app }; app=${app%%,*}
  pg -c "INSERT INTO person (app_id, user_id, traits) SELECT $app, 'user-$1-' || n, jsonb_build_object('plan', E'a\\\\b\\n\"' || n) FROM generate_series(1, 500) n" \
     -c "INSERT INTO install (app_id, id, platform) SELECT $app, gen_random_uuid(), 'web' FROM generate_series(1, 500)" \
     -c "INSERT INTO visitor (app_id, id, install_id, person_id, linked_at) SELECT $app, ('00000000-0000-4000-8000-' || lpad(n::text, 12, '0'))::uuid, i.id, p.id, now() FROM (SELECT id, row_number() OVER () n FROM install WHERE app_id = $app) i JOIN (SELECT id, row_number() OVER () n FROM person WHERE app_id = $app) p USING (n)" \
     -c "INSERT INTO sign_in_provider (kind, name, issuer, client_id, client_secret) VALUES ('oidc', 'P$1', 'https://x', 'c', decode('00ff5c0a27', 'hex'))" \
     -c "INSERT INTO control (app_id, key, kind, name, value) VALUES ($app, 'limit_$1', 'json', 'Limit', '{\"a\":[1,null,\"é\"]}')"
  ch "INSERT INTO events SELECT $app, ['open', 'save', 'pdf export'][number % 3 + 1], now64(3) - number * 60 AS at, at, toDate(at), generateUUIDv4(1), generateUUIDv4(2), toUUID(concat('00000000-0000-4000-8000-', leftPad(toString(intDiv(number, 40)), 12, '0'))), toUUID(concat('00000000-0000-4000-9000-', leftPad(toString(intDiv(number, 10)), 12, '0'))), 'web', '1.$1', 'DE', '', 'Köln', '{\"n\":' || toString(number) || '}' FROM numbers(20000)"
  ch "INSERT INTO links SELECT $app, toUUID(concat('00000000-0000-4000-8000-', leftPad(toString(number + 1), 12, '0'))), generateUUIDv4() FROM numbers(500)"
}
# forget <user>: deletes the person with a line as "deletions list" prints them
forget() {
  pg -c "SELECT json_build_object('app', v.app_id, 'whole_app', false, 'user_hash', repeat('ab', 32), 'visitor_hashes', json_build_array(encode(sha256(convert_to(v.app_id || ':' || v.id, 'UTF8')), 'hex')), 'requested_at', now()) FROM visitor v JOIN person p ON p.id = v.person_id WHERE user_id = '$1'" |
    dc run --rm -T migrate deletions apply
}
# without <pattern of names> <file>: some change with every deletion, and when the nightly work ran
without() { grep -vE "^postgres\|(deletion|nightly$1)\||deletion_id_seq" "$2"; }
# traces <user number>: rows of this visitor of the first app in each table of ClickHouse
traces() {
  local table; for table in events activity visits links; do ch "SELECT count() FROM $table WHERE app = 1 AND visitor = toUUID('00000000-0000-4000-8000-' || leftPad('$1', 12, '0'))"; done | xargs
}
sets() { ./deploy/restore.sh | tail -n +2 | tr -d ' '; }
refused() { local text; ! text=$("${@:2}" 2>&1) || fail "${*:2} was not refused"; grep -q "$1" <<<"$text" || fail "not refused with \"$1\" but: $text"; echo "ok: refused, $1"; }

dc up -d --wait postgres clickhouse valkey; dc run --rm -T migrate </dev/null
more 1; contents > one; ./deploy/backup.sh; sleep 1
more 2; ./deploy/backup.sh; sleep 1
more 3; ./deploy/backup.sh
[ "$(sets | wc -l)" = 3 ] || fail "not three backups"; first=$(sets | head -1)
echo "ClickHouse in the three backups, KB:" $(box 'du -sk */*/clickhouse | cut -f1')
open="$(box 'find . -perm /077 | wc -l') $(stat -c %a backups)"; [ "$open" = "0 700" ] || fail "others can read the backups: $open"; echo "ok: others cannot read the backups"

# What fails leaves nothing that looks like a backup, and deletes no old one.
box 'mkdir -p 20200101T000000Z/20200101T000000Z; touch 20200101T000000Z/20200101T000000Z/complete'
refused "may come back" ./deploy/restore.sh 20200101T000000Z --overwrite
pg -c "CREATE TABLE broken (a int)" -c "INSERT INTO broken VALUES (1)" -c "CHECKPOINT"
path=$(pg -c "SELECT current_setting('data_directory') || '/' || pg_relation_filepath('broken')")
dc exec -T postgres rm "$path" </dev/null; dc restart postgres; dc up -d --wait postgres
sleep 1; refused "no new backup" ./deploy/backup.sh
[ "$(sets | wc -l) $(box 'ls -d 20*/20* | wc -l')" = "4 4" ] || fail "a failed backup changed something"; echo "ok: a failed backup leaves nothing and deletes nothing"
pg -c "DROP TABLE broken"
./deploy/backup.sh; [ "$(sets | head -1)" = "$first" ] || fail "an old week is still there"; echo "ok: a good backup deletes the old week"

contents > before
refused "has data" ./deploy/restore.sh latest
file=$(box "find $first/$first/clickhouse -name '*.bin' | sort | tail -1")
box "cp -p '$file' /tmp/kept; printf X | dd of='$file' conv=notrunc 2>/dev/null"
refused "is damaged" ./deploy/restore.sh latest --overwrite
box "cp -p /tmp/kept '$file'"
contents > after; same before after "a refused restore changed nothing"

# Somebody is deleted after the last backup, and only the list of that is saved. Then everything is lost but the backups.
found=$(traces 7); [[ " $found " != *" 0 "* ]] || fail "the test needs rows in every table: $found"
forget user-1-7; contents > deleted; more 4; sleep 1; ./deploy/backup.sh
box "rm -r $first/$(sets | tail -1)"
dc down -v --timeout 1
start=$SECONDS; ./deploy/restore.sh latest; echo "restored in $((SECONDS - start)) s"
contents > after; same <(without '' deleted) <(without '' after) "everything is back, and the deleted person is not"
[ "$(traces 7) $(pg -c "SELECT count(*) FROM person WHERE user_id = 'user-1-7'")" = "0 0 0 0 0" ] || fail "a deleted person came back: $(traces 7)"; echo "ok: before the backup was restored the person had $found rows in events, activity, visits, links, now none"
[ "$(curl -s -o /dev/null -w '%{http_code}' --cacert deploy/certs/cert.pem "https://127.0.0.1:$port/health")" = 200 ] || fail "the services do not run"; echo "ok: the services run"

# A backup while ClickHouse puts its files together and removes hidden rows, and while the writer does its nightly work.
dc stop writer
ch "INSERT INTO events SELECT 999, 'x', now64(3), now64(3), today(), generateUUIDv4(1), generateUUIDv4(2), generateUUIDv4(3), generateUUIDv4(4), 'web', '1', '', '', '', '{}' FROM numbers(20000)"
for table in events activity visits; do ch "DELETE FROM $table WHERE app = 999"; done
contents > before; pg -c "UPDATE nightly SET ran_at = '2000-01-01'"
( while [ ! -e stop ]; do for table in events activity visits links; do ch "OPTIMIZE TABLE $table FINAL"; done; done ) & busy=$!
( dc start writer ) & sleep 1; ./deploy/backup.sh; touch stop; wait $busy
for _ in $(seq 60); do [ "$(pg -c "SELECT ran_at > now() - interval '5 minutes' FROM nightly")" = t ] && break; sleep 1; done
[ "$(pg -c "SELECT ran_at > now() - interval '5 minutes' FROM nightly")" = t ] || fail "the nightly work did not run"
./deploy/restore.sh latest --overwrite; contents > after
same <(without '' before) <(without '' after) "a backup during the nightly work is good"

# Somebody is deleted and no backup ran since. The database still answers, so the restore asks it.
forget user-1-8
./deploy/restore.sh "$first" --overwrite
[ "$(pg -c "SELECT count(*), count(*) FILTER (WHERE user_id IN ('user-1-7', 'user-1-8')) FROM person")" = "498|0" ] || fail "a deleted person came back"
# In ClickHouse the server hides their events too, so only the numbers of PostgreSQL say that the rest is there.
[ "$(traces 7) $(traces 8)" = "0 0 0 0 0 0 0 0" ] || fail "ClickHouse still has them: $(traces 7) $(traces 8)"
contents > after; same <(without '|person|visitor|install' one | grep -E '^(postgres|table)') <(without '|person|visitor|install' after | grep -E '^(postgres|table)') "the first backup is back, without the two deleted people"

box 'touch restore-pending.jsonl'; refused "a restore did not finish" ./deploy/backup.sh; box 'rm restore-pending.jsonl'
refused "list of deletions could not be saved" env DWELL_IMAGE=postgres:18-alpine ./deploy/backup.sh
refused "from 14 to 80" env DWELL_BACKUP_DAYS=7 ./deploy/backup.sh

# After a week a new one starts with everything.
old=$(date -u -d '8 days ago' +%Y%m%dT%H%M%SZ)
box "for set in $first/20*; do [ \$set = $first/$first ] || rm -r \$set; done; mv $first/$first $first/$old; mv $first $old"
./deploy/backup.sh | tee said; grep -q ', everything,' said && [ "$(sets | wc -l)" = 2 ] || fail "no new week"; echo "ok: a new week starts with everything"
echo "all passed"
