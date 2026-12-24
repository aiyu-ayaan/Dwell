# Run Dwell

| File | For | Address |
| --- | --- | --- |
| `docker-compose.local.db.yml` | Only the databases, for `pnpm dev`, `cargo test` and one service with cargo | PostgreSQL 15432, ClickHouse 18123, Valkey 16379 |
| `docker-compose.local.yml` | The whole product, built from this folder | https://localhost:8443 |
| `docker-compose.yml` | A real installation with released images. **No image is published yet** | https://localhost:8443 |

`pnpm dev` runs the services with cargo and the pages with Astro, at http://localhost:4321, with data apart from `pnpm start`. The last two read their passwords and settings from `.env` in the repository root ([.env.example](../.env.example)), which is never committed, and use the same port, so run one at a time. `docker-compose.local.yml` is `docker-compose.yml` plus `build.yml`, so what is tested is what is released.

## Services

```text
 apps ─► nginx ─► intake (2 copies) ─► Valkey ─► writer ─► ClickHouse
           │        └── keys ── PostgreSQL ◄── migrate (runs once at each start)
 team ─────┴────► admin ───────────────┘
```

One program, `dwell-server`, is started with a different command for each service. So there is one image to build and release, and each service can still be stopped, updated and multiplied alone.

| Service | Does | Copies |
| --- | --- | --- |
| `nginx` | The only open port. Spreads requests, limits them for each address, sets the visitor's address | 1 |
| `migrate` | Creates and updates the tables, then ends | 1 |
| `intake` | Checks events, finds the place, puts them in the queue, answers with a receipt | `INTAKE_COPIES`, 2 |
| `admin` | The admin app: its pages, team sign-in, roles, apps and keys: [12-team-access.md](../development/docs/12-team-access.md) | `ADMIN_COPIES`, 1 |
| `writer` | Moves groups from the queue to ClickHouse. Finishes deletions, and once a day after 02:00 UTC removes deleted data from disk | `WRITER_COPIES`, 1 |

The databases are in a network without a way in or out.

## Daily work

`pnpm dev` in the repository root is enough: no image and no page build. The first person signs up and is the owner. For the tests, or to run one service with cargo:

```sh
docker compose -f docker-compose.local.db.yml up -d --wait
export CARGO_TARGET_DIR=~/.cache/dwell-target            # only when the repository is on NTFS
cargo run -p dwell-server -- migrate
cargo run -p dwell-server -- create-app "My app" web,desktop Asia/Kolkata   # prints the key
cargo run -p dwell-server -- intake                      # http://127.0.0.1:18080
cargo run -p dwell-server -- writer
DWELL_SECRET_KEY=$(openssl rand -base64 32) cargo run -p dwell-server -- admin   # http://127.0.0.1:18081, keep the key to keep stored secrets
cargo test -p dwell-server --test admin                  # sign-in and roles, needs these databases
```

## The whole product

```sh
cp .env.example .env   # once, then fill in the first four
./deploy/make-cert.sh  # once, a certificate for localhost
docker compose -f docker-compose.local.yml up -d --build --wait
./deploy/test.sh       # sends events while parts are stopped, and counts them
docker compose -f docker-compose.local.yml down          # add -v to delete the data too
```

## A real installation

1. Copy `.env.example` to `.env` in the repository root and fill in the first four. Keep a copy of `DWELL_SECRET_KEY` outside the server.
2. Run `./server/scripts/fetch.sh` for the location database. Without it Dwell works and no places are known.
3. Put the certificate in `deploy/certs/` as `cert.pem` (with its chain) and `key.pem`. After renewing it run `docker compose exec nginx nginx -s reload`.
4. Set `DWELL_LISTEN=0.0.0.0:443`, `DWELL_LISTEN_HTTP=0.0.0.0:80` and `DWELL_PUBLIC_URL=https://your.domain`.
5. Run `docker compose up -d --wait`.
6. Run `docker compose run --rm migrate invite-owner you@example.com` and open the link.

Without step 4 Dwell listens on this computer only. Another proxy in front must also use HTTPS towards Dwell. If it has a public address, add it to `TRUSTED_PROXIES`, otherwise places are those of the proxy. nginx limits requests for each address it sees, so behind such a proxy all visitors share one limit.

`dwell-server reset-second-factor <email>` takes away the second factor of somebody who lost the phone and the recovery codes, and ends their sessions. It is for the last owner. For others, an owner does it on the team page.

`dwell-server sign-in-key <app id>` makes a new key with which the company's backend says who signed in, as the settings of the app do. The key before stops working. An app that uses Firebase, Auth0, Keycloak or a similar service needs no such key: choose the service in the settings of the app. The `admin` service then reads its public keys, so it needs a way out to the internet; the `intake` needs none.

### After restoring a backup

A backup brings back people who were deleted after it was made. So save the list of deletions often, and not only inside the backup of PostgreSQL. It holds hashes, no names:

```sh
docker compose run --rm -T migrate deletions list > deletions.jsonl
```

After a restore of PostgreSQL or ClickHouse, before apps can send again:

```sh
docker compose run --rm -T migrate deletions apply < deletions.jsonl
```

It deletes these people again and is safe to repeat. If it stops with an error, run it again. Records are kept for 90 days, so do not keep backups for longer.

Changing `POSTGRES_PASSWORD` in `.env` later does not change it in an existing database.

## Settings of the program

| Variable | Default | For |
| --- | --- | --- |
| `DATABASE_URL` | the local databases | all |
| `CLICKHOUSE_URL`, `CLICKHOUSE_USER`, `CLICKHOUSE_PASSWORD` | the local databases | `migrate`, `writer`, `admin`, `deletions apply` |
| `VALKEY_URL` | the local databases | `intake`, `admin`, `writer` |
| `LISTEN` | `127.0.0.1:18080`, admin `127.0.0.1:18081` | `intake`, `admin` |
| `DWELL_SECRET_KEY` | none, needed | `admin`, `intake`, `sign-in-key`: encrypts stored credentials, the secrets of second factors and the keys for sign-ins, and hashes the IDs of deleted users. The same everywhere |
| `DWELL_PUBLIC_URL` | `https://localhost:8443` | `admin`, `invite-owner`: links, callbacks, and the only page that may send changes |
| `TRUSTED_PROXIES` | `127.0.0.0/8` | `intake`: networks whose `X-Forwarded-For` is believed |
| `LOGIN_NETWORKS` | none | `admin`: networks besides the public internet in which login services of apps may be, for example `10.1.2.0/24`. It never reads from others. Their HTTPS certificate must be one that computers trust |
| `ADMIN_FILES` | `admin/dist` | `admin`: folder of the built admin app |
| `LOCATION_FILE` | `server/data/city.mmdb` | `intake` |
| `MAX_ACTIVE` | `1000` | `intake`: requests handled at once, for each copy |

## Rules

- **No addresses in logs.** nginx writes the visitor's address into each error line, so its error log is off apart from failures at start. Look at the status codes in the access log and at the logs of the services.
- **Valkey** saves always and never evicts. When `QUEUE_MEMORY` is full, the intake answers 503 and the apps keep their events.
- **A new service** is one more command in `server/src/main.rs`, one more block in `docker-compose.yml` with a port of its own and one `location` in `nginx/nginx.conf`.
- **A migration file** that was released is never changed. Add a new one in `server/migrations/`. ClickHouse files must also be added to the list in `server/src/migrate.rs`, and every statement in them must be safe to repeat.
