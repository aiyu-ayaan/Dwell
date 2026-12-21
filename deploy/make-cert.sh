#!/usr/bin/env bash
# Makes a certificate for trying Dwell on this computer. Browsers warn about it. A real installation needs a real one.
set -euo pipefail
cd "$(dirname "$0")"; mkdir -p certs
[ ! -e certs/key.pem ] || { echo "deploy/certs/ already has a certificate"; exit 0; }
umask 077
openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes -days 365 -subj "/CN=localhost" \
  -addext "subjectAltName=DNS:localhost,IP:127.0.0.1" -keyout certs/key.pem -out certs/cert.pem 2>/dev/null
echo "made deploy/certs/cert.pem and key.pem"
