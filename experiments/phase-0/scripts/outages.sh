#!/usr/bin/env bash
# Breaks one part while 200 devices create 1,000 events a second, then compares created and stored events.
# usage: outages.sh <scenario>...      Every scenario takes about 25 seconds.
set -uo pipefail
cd "$(dirname "$0")/.."
BIN=${CARGO_TARGET_DIR:-/var/tmp/dwell-phase0-target}/release
CH() { curl -sf --data-binary "$1" 'http://127.0.0.1:18123/?database=dwell'; }
start_server() { "$BIN/server" >>/tmp/dwell-server.log 2>&1 & SERVER=$!; }
cleanup() { kill ${SERVER:-} ${PROXY:-} 2>/dev/null; docker compose up -d >/dev/null 2>&1; }
trap cleanup EXIT
fault() { # at second 4 it breaks, at second 11 it is repaired
  sleep 4
  case $1 in
    server) kill -9 "$SERVER" ;;
    clickhouse|valkey|postgres) docker compose kill -s KILL "$1" >/dev/null 2>&1 ;;
    portal|lose-receipt) curl -s -XPOST "127.0.0.1:18081/mode/$1" ;;
  esac
  sleep 3
  [ "$1" = postgres ] && echo "  answer while PostgreSQL is down: HTTP $(curl -s -o /dev/null -w '%{http_code}' -d hello 127.0.0.1:18080/v1/answers)"
  sleep 4
  case $1 in
    server) start_server ;;
    clickhouse|valkey|postgres) docker compose start "$1" >/dev/null 2>&1 ;;
    portal|lose-receipt) curl -s -XPOST "127.0.0.1:18081/mode/ok" ;;
  esac
}
start_server; "$BIN/devices" proxy & PROXY=$!; sleep 1
for s in "$@"; do
  run="$s-$(date +%s)"
  target=http://127.0.0.1:18080; case $s in portal|lose-receipt) target=http://127.0.0.1:18081 ;; esac
  URL=$target "$BIN/devices" run "$run" 200 1000 15 >"/tmp/dwell-$run" & DEV=$!
  fault "$s"; wait "$DEV"; cat "/tmp/dwell-$run"
  for _ in $(seq 60); do w=$(curl -s 127.0.0.1:18080/stats); case $w in waiting=0*) break ;; esac; sleep 0.5; done; sleep 1.5
  created=$(grep -oP 'created=\K\d+' "/tmp/dwell-$run")
  read -r rows unique final < <(CH "SELECT (SELECT count() FROM events WHERE project=9 AND name='$run'), (SELECT uniqExact(event_id) FROM events WHERE project=9 AND name='$run'), (SELECT count() FROM events FINAL WHERE project=9 AND name='$run')")
  echo "  created $created | stored rows $rows | different events $unique | counted with FINAL $final | LOST $((created - unique)) | repeats $((rows - unique))"
done
