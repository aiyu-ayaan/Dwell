#!/usr/bin/env bash
# Runs every location test. Downloads the databases first if they are missing (about 60 MB).
set -euo pipefail
cd "$(dirname "$0")/.."
[ -f data/city.mmdb ] && [ -f data/city-test.mmdb ] || ./scripts/fetch.sh
cargo test -p dwell-server --no-fail-fast -- --nocapture
cargo run --release -q --example locate speed
