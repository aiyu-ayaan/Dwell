#!/usr/bin/env bash
# 100,000 devices come back after an outage, each with 20 waiting events. usage: herd.sh <spread seconds>
cd "$(dirname "$0")/.."; ulimit -n "$(ulimit -Hn)"
BIN=${CARGO_TARGET_DIR:-/var/tmp/dwell-phase0-target}/release
"$BIN/server" >>/tmp/dwell-server.log 2>&1 & S=$!; trap 'kill $S $D 2>/dev/null' EXIT TERM; sleep 1
run="herd$1-$(date +%s)"
"$BIN/devices" herd "$run" 100000 "$1" & D=$!
peak=0; while kill -0 $D 2>/dev/null; do w=$(curl -s -m 2 127.0.0.1:18080/stats | grep -oP 'waiting=\K\d+'); [ "${w:-0}" -gt $peak ] && peak=$w; sleep 0.3; done
t=$SECONDS; for _ in $(seq 100); do curl -s 127.0.0.1:18080/stats | grep -q 'waiting=0 ' && break; sleep 0.5; done; sleep 1
echo "  most batches waiting: $peak | queue empty $((SECONDS - t)) s after the last device | server memory $(awk '/VmHWM/{print int($2/1024)}' /proc/$S/status) MB"
echo "  $(curl -s 'http://127.0.0.1:18123/?database=dwell' --data-binary "SELECT 'different events stored', uniqExact(event_id) FROM events WHERE project=9 AND name='$run'")"
