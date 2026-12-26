#!/usr/bin/env bash
# Checks the whole product through nginx, also while parts are stopped. Takes about a minute.
#   docker compose -f docker-compose.local.yml up -d --build --wait && ./deploy/test.sh
# It stops and starts services and adds two apps and an owner to the local installation, and removes them at the end. Never point it at a real one.
set -euo pipefail
cd "$(dirname "$0")/.."
dc() { docker compose -f docker-compose.local.yml "$@"; }
ch() { dc exec -T clickhouse clickhouse-client --user dwell --password "$CLICKHOUSE_PASSWORD" -d dwell -q "$1"; }
fail() { echo "FAILED: $1"; exit 1; }
source .env
url=https://${DWELL_LISTEN:-127.0.0.1:8443}
curl() { command curl --cacert deploy/certs/cert.pem "$@"; }
dc up -d --wait >/dev/null 2>&1 # "pnpm dev" shows other pages. This is about the product
app=$(dc run --rm -T migrate create-app "Test $(date +%s)" web 2>/dev/null); echo "${app%%,*}"
id=${app#app }; id=${id%%,*}; key=${app##* }
sent=0; jar=$(mktemp); tester=test-$(date +%s)@dwell.example
# Only what this run made. An owner that stays would also hide the sign-up of the first person.
clean() {
  rm -f "$jar"
  dc up -d --wait >/dev/null 2>&1 || true
  dc exec -T postgres psql -qU dwell -d dwell -c "DELETE FROM team_member WHERE email = '$tester'" -c "DELETE FROM app WHERE id IN ($id, ${id2:-$id})" || echo "not cleaned: $tester, app $id ${id2:-}"
  for table in events activity visits links; do ch "DELETE FROM $table WHERE app IN ($id, ${id2:-$id})" || true; done
}
trap clean EXIT
dc exec -T nginx nginx -s reload 2>/dev/null # it reads its file only when told

# send <expected status>: one batch with one event. Like an app it tries again after 503, and only then
send() {
  local now event status; now=$(date +%s%3N); event=$(uuidgen)
  body='{"batch":"'$(uuidgen)'","sent_at":'$now',"install":"'$(uuidgen)'","platform":"web","events":[{"event_id":"'$event'","ts":'$now',"visitor":"'$(uuidgen)'","session":"'$(uuidgen)'","name":"open","version":"1","props":{"pages":7}}]}'
  status=$(post)
  for _ in $(seq 20); do [ "$1 $status" = '200 503' ] || break; sleep 0.5; status=$(post); done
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

api() { curl -s -m 20 -b "$jar" -c "$jar" -H "origin: $DWELL_PUBLIC_URL" -H 'content-type: application/json' "$@"; }
status() { api -o /dev/null -w '%{http_code}' "$@"; }
link=$(dc run --rm -T migrate invite-owner $tester 2>/dev/null)
password=$(uuidgen)
[ "$(status $url/api/me)" = 401 ] || fail "the admin API is open"
for page in / /index.html /settings/; do [ "$(status $url$page)" = 303 ] || fail "$page opens without a session"; done
[ "$(status -d '{"token":"'"${link#*#}"'","name":"Test","password":"'$password'"}' $url/api/invites/accept)" = 204 ] || fail "invite"
[ "$(status -X POST $url/api/sign-out)" = 204 ] && [ "$(status $url/api/me)" = 401 ] || fail "sign-out"
# Only now: while nobody is in the team, the sign-in page sends on to the sign-up of the first person.
api $url/sign-in/ | grep -q 'Sign in, Dwell' || fail "no sign-in page"; echo "ok: without a session the sign-in page opens"
[ "$(status -d '{"email":"'$tester'","password":"'$password'"}' $url/api/sign-in)" = 204 ] || fail "sign-in"
[ "$(status $url/)" = 200 ] || fail "no page after sign-in"
made=$(api -d '{"name":"Made in the API","platforms":["web","android"]}' $url/api/apps); key=$(grep -o 'app_[0-9a-f]*' <<<"$made"); id2=$(grep -o '"id":[0-9]*' <<<"$made"); id2=${id2#*:}
[ "$(status -d '{"key":"pdf_export","kind":"switch","name":"PDF","value":true}' $url/api/apps/$id2/controls)" = 201 ] || fail "a control"
sleep 11
send 200; sent=$((sent - 1)); echo "ok: owner signs in, adds an app, and its key works"
app() { curl -s -m 20 -H "x-app-key: $key" -H 'content-type: application/json' -d "$2" $url/v1/$1; }
[ "$(app config '{"install":"'$(uuidgen)'","platform":"web","version":"1"}')" = '{"values":{"pdf_export":true}}' ] || fail "the app does not get its control"
ask='{"install":"'$(uuidgen)'","platform":"web","version":"1"}'; tag=$(curl -s -m 20 --compressed -D - -o /dev/null -H "x-app-key: $key" -H 'content-type: application/json' -d "$ask" $url/v1/config | grep -i '^etag:' | cut -d' ' -f2- | tr -d '\r')
[ "$(curl -s -m 20 -o /dev/null -w '%{http_code}' -H "if-none-match: $tag" -H "x-app-key: $key" -H 'content-type: application/json' -d "$ask" $url/v1/config)" = 304 ] || fail "an app with the current values gets them again"
note=$(uuidgen); for _ in 1 2; do app feedback '{"id":"'$note'","install":"'$note'","platform":"web","version":"1","kind":"idea","message":"Hello"}' | grep -q "$note" || fail "feedback"; done
[ "$(api $url/api/feedback?app=$id2 | grep -o "$note" | wc -l)" = 1 ] || fail "feedback is not there exactly once"
for _ in $(seq 20); do fields=$(api $url/api/apps/$id2/fields); grep -q '"pages"' <<<"$fields" && break; sleep 0.5; done
grep -q '"pages"' <<<"$fields" || fail "the custom field is not there: $fields"; echo "ok: a custom field appears by itself"
# One person on two devices. Python plays the company's backend, which signs who it is.
secret=$(api -X POST $url/api/apps/$id2/sign-in-key | grep -o '"key":"[^"]*"' | cut -d'"' -f4); [ -n "$secret" ] || fail "no key for sign-ins"
token() { python3 -c 'import base64,hashlib,hmac,json,sys
b=lambda x: base64.urlsafe_b64encode(x).rstrip(b"=").decode()
s=b(b"{\"alg\":\"HS256\"}")+"."+b(json.dumps({"sub":sys.argv[1]}).encode())
print(s+"."+b(hmac.new(sys.argv[2].encode(),s.encode(),hashlib.sha256).digest()))' "$1" "$2"; }
identify() { curl -s -m 20 -o /dev/null -w '%{http_code}' -H "x-app-key: $key" -H 'content-type: application/json' -d '{"install":"'$1'","visitor":"'$1'","platform":"web","token":"'"$2"'"}' $url/v1/identify; }
a=$(uuidgen); b=$(uuidgen); sleep 11
[ "$(identify $a "$(token anna wrong)")" = 403 ] || fail "a token with a wrong key is accepted"
for who in $a $b $b; do [ "$(identify $who "$(token anna "$secret")")" = 200 ] || fail "nobody was linked"; done
[ "$(identify $a "$(token ben "$secret")")" = 409 ] || fail "a visitor got a second person"
for _ in $(seq 40); do linked=$(ch "SELECT uniqExact(visitor), uniqExact(person) FROM links WHERE app = $id2" | tr '\t' ' '); [ "$linked" = "2 1" ] && break; sleep 0.5; done
[ "$linked" = "2 1" ] || fail "two devices are not one person: $linked"; echo "ok: one person signs in on two devices and is one"
# A no on one device counts on the other. Then the company's backend deletes the person.
now=$(date +%s%3N); app consent '{"install":"'$a'","visitor":"'$a'","platform":"web","sent_at":'$now',"choices":[{"purpose":"analytics","agreed":false,"at":'$now'}]}' | grep -q '"refused_purposes":\["analytics"\]' || fail "a refusal is not saved"
app identify '{"install":"'$b'","visitor":"'$b'","platform":"web","token":"'"$(token anna "$secret")"'"}' | grep -q '"refused_purposes":\["analytics"\]' || fail "a refusal does not count on the other device"
server=$(api -X POST $url/api/apps/$id2/server-key | grep -o 'secret_[^"]*'); people() { curl -s -m 20 -o /dev/null -w '%{http_code}' -H "authorization: Bearer $1" "${@:2}" "$url/v1/people?user=anna"; }
[ "$(people "$key")" = 401 ] || fail "the key of an app exports people"
[ "$(people "$server") $(people "$server" -X DELETE) $(people "$server")" = '200 204 404' ] || fail "the backend cannot export and delete a person"
for _ in $(seq 40); do linked=$(ch "SELECT count() FROM links WHERE app = $id2"); [ "$linked" = 0 ] && break; sleep 0.5; done
[ "$linked" = 0 ] || fail "a deleted person is still linked"; echo "ok: a no counts everywhere, and the backend exports and deletes a person"
[ "$(curl -s -o /dev/null -w '%{http_code}' $url/v1/unknown)" = 404 ] || fail "an app is sent to the admin app"; echo "ok: the app gets its control, and feedback arrives once"
[ "$(curl -s -o /dev/null -w '%{http_code}' -b "$jar" -H 'origin: https://evil.example' -X POST $url/api/apps)" = 403 ] || fail "another website can use the cookie"
echo "ok: other websites are refused"

# The admin service comes back first and takes the address of an intake. No app may ever be told that its key is refused.
dc rm -sf intake admin >/dev/null 2>&1; dc up -d --no-deps admin 2>/dev/null; dc up -d --no-deps intake 2>/dev/null
for _ in $(seq 40); do code=$(post); [[ $code = 200 || $code = 503 ]] || fail "apps got $code while services were replaced"; sleep 0.25; done
[ "$code" = 200 ] || fail "no intake after replacing it"; echo "ok: services replaced, apps wait and nothing worse"

api -X PUT -d '{"only_listed":true}' $url/api/apps/$id2/android-builds >/dev/null
for _ in $(seq 40); do heads=$(curl -s -m 20 -D - -o /dev/null -H "x-app-key: $key" -H 'content-type: application/json' -d '{"install":"'$(uuidgen)'","platform":"android","version":"1"}' $url/v1/config); grep -qi '^x-dwell-challenge:' <<<"$heads" && break; sleep 0.5; done
grep -q ' 503' <<<"$heads" && grep -qi '^x-dwell-challenge:' <<<"$heads" || fail "an Android build without proof is not asked for one: $heads"; echo "ok: an app that wants proof blocks an Android build without it"
api -X PUT -d '{"only_listed":false}' $url/api/apps/$id2/android-builds >/dev/null
agent=$(api -d '{"name":"Test"}' $url/api/me/agents | grep -o 'dwell_agent_[^"]*')
mcp() { curl -s -m 20 -H "authorization: Bearer $1" -H 'content-type: application/json' -d '{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"list_apps"}}' $url/mcp; }
mcp "$agent" | grep -q 'Made in the API' || fail "an agent cannot list the apps"
mcp dwell_agent_wrong | grep -q 'Send an agent token' || fail "a wrong token is accepted"; echo "ok: an AI agent reads with its token"

codes=$(body='{}'; for _ in $(seq 600); do echo "url = $url/v1/batch"; echo 'output = /dev/null'; done | curl -s -Z --parallel-max 50 -d '{}' -w '%{http_code}\n' -K - | sort | uniq -c)
grep -q 429 <<<"$codes" || fail "no request limit: $codes"; echo "ok: request limit"
! dc logs nginx intake admin writer 2>&1 | grep -E '\b(172|192)\.[0-9]+\.[0-9]+\.[0-9]+' || fail "an address is in the logs"
echo "ok: no address in the logs"
