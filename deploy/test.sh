#!/usr/bin/env bash
# Checks the whole product through nginx, also while parts are stopped. Takes about a minute.
#   docker compose -f docker-compose.local.yml up -d --build --wait && ./deploy/test.sh
# It stops and starts services and adds an app to the local installation. Never point it at a real one.
set -euo pipefail
cd "$(dirname "$0")/.."
dc() { docker compose -f docker-compose.local.yml "$@"; }
ch() { dc exec -T clickhouse clickhouse-client --user dwell --password "$CLICKHOUSE_PASSWORD" -d dwell -q "$1"; }
fail() { echo "FAILED: $1"; exit 1; }
source .env
url=https://${DWELL_LISTEN:-127.0.0.1:8443}
curl() { command curl --cacert deploy/certs/cert.pem "$@"; }
app=$(dc run --rm -T migrate create-app "Test $(date +%s)" web 2>/dev/null); echo "${app%%,*}"
id=${app#app }; id=${id%%,*}; key=${app##* }
sent=0

# send <expected status>: one batch with one event
send() {
  local now event status; now=$(date +%s%3N); event=$(uuidgen)
  body='{"batch":"'$(uuidgen)'","sent_at":'$now',"install":"'$(uuidgen)'","platform":"web","events":[{"event_id":"'$event'","ts":'$now',"visitor":"'$(uuidgen)'","session":"'$(uuidgen)'","name":"open","version":"1"}]}'
  status=$(post)
  [ "$status" = "$1" ] || fail "expected $1, got $status"
  [ "$1" != 200 ] || sent=$((sent + 1))
}
post() { curl -s -m 20 -o /dev/null -w '%{http_code}' -H "x-app-key: $key" -H 'content-type: application/json' -d "$body" $url/v1/batch || true; }
stored() {
  for _ in $(seq 60); do [ "$(ch "SELECT count() FROM events FINAL WHERE app = $id" 2>/dev/null)" = "$sent" ] && { echo "ok: $1, $sent events"; return; }; sleep 0.5; done
  fail "$1: sent $sent, stored $(ch "SELECT count() FROM events FINAL WHERE app = $id")"
}

sleep 11 # every intake loads new keys within 10 seconds

for _ in $(seq 20); do send 200; done; stored "all parts running"
post >/dev/null; [ "$(post)" = 200 ]; stored "the same batch again counts once"

dc stop -t 5 clickhouse 2>/dev/null; for _ in $(seq 10); do send 200; done
dc kill writer 2>/dev/null; dc up -d --wait clickhouse writer 2>/dev/null; stored "ClickHouse stopped, writer killed"

dc stop -t 5 postgres 2>/dev/null; for _ in $(seq 10); do send 200; done
dc start postgres 2>/dev/null; stored "PostgreSQL stopped"

dc kill valkey 2>/dev/null; send 503; dc start valkey 2>/dev/null
for _ in $(seq 20); do [ "$(post)" = 200 ] && { sent=$((sent + 1)); break; }; sleep 0.5; done; stored "Valkey killed"

docker kill "$(dc ps -q intake | head -1)" >/dev/null; for _ in $(seq 10); do send 200; done
dc up -d --wait intake 2>/dev/null; stored "one of two intakes killed"

[ "$(curl -s -o /dev/null -w '%{http_code}' http://${DWELL_LISTEN_HTTP:-127.0.0.1:8080}/v1/batch)" = 301 ] || fail "HTTP is not sent to HTTPS"
! curl -s --tls-max 1.1 $url/health >/dev/null || fail "old TLS is accepted"; echo "ok: only HTTPS"
codes=$(body='{}'; for _ in $(seq 600); do echo "url = $url/v1/batch"; echo 'output = /dev/null'; done | curl -s -Z --parallel-max 50 -d '{}' -w '%{http_code}\n' -K - | sort | uniq -c)
grep -q 429 <<<"$codes" || fail "no request limit: $codes"; echo "ok: request limit"
! dc logs nginx intake writer 2>&1 | grep -E '\b(172|192)\.[0-9]+\.[0-9]+\.[0-9]+' || fail "an address is in the logs"
echo "ok: no address in the logs"
