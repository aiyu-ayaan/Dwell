#!/usr/bin/env bash
# Downloads the location databases into data/, which is not committed.
#   DB-IP City Lite, CC BY 4.0, https://db-ip.com. A product that shows its results must link to DB-IP.
#   MaxMind's city test file, Apache-2.0 or MIT. Invented places with known answers.
# usage: fetch.sh [year-month]
set -euo pipefail
cd "$(dirname "$0")/.."; mkdir -p data
month=${1:-2026-12}
get() { curl --fail --location --silent --show-error --proto '=https' -o "$2.part" "$1" && mv "$2.part" "$2"; }
get https://raw.githubusercontent.com/maxmind/MaxMind-DB/main/test-data/GeoIP2-City-Test.mmdb data/city-test.mmdb &
get "https://download.db-ip.com/free/dbip-city-lite-$month.mmdb.gz" data/city.mmdb.gz
wait $!
gunzip -f data/city.mmdb.gz
ls -l data
