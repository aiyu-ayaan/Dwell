# Run Dwell

| File | For | Address |
| --- | --- | --- |
| `docker-compose.local.db.yml` | Daily work: only the databases. Run the services with cargo | PostgreSQL 15432, ClickHouse 18123, Valkey 16379 |
| `docker-compose.local.yml` | The whole product, built from this folder | http://127.0.0.1:8080 |
| `docker-compose.yml` | A real installation with released images. **No image is published yet** | http://127.0.0.1:8080 |

Each has its own data. The last two read their passwords and settings from `.env` in the repository root ([.env.example](../.env.example)), which is never committed, and use the same port, so run one at a time. `docker-compose.local.yml` is `docker-compose.yml` plus `build.yml`, so what is tested is what is released.

## Services

```text
 apps ─► nginx ─► intake (2 copies) ─► Valkey ─► writer ─► ClickHouse
                    │                              
                    └── keys ── PostgreSQL ◄── migrate (runs once at each start)
```

One program, `dwell-server`, is started with a different command for each service. So there is one image to build and release, and each service can still be stopped, updated and multiplied alone.

| Service | Does | Copies |
| --- | --- | --- |
| `nginx` | The only open port. Spreads requests, limits them for each address, sets the visitor's address | 1 |
| `migrate` | Creates and updates the tables, then ends | 1 |
| `intake` | Checks events, finds the place, puts them in the queue, answers with a receipt | `INTAKE_COPIES`, 2 |
| `writer` | Moves groups from the queue to ClickHouse | `WRITER_COPIES`, 1 |

The databases are in a network without a way in or out.

## Daily work

```sh
docker compose -f docker-compose.local.db.yml up -d --wait
export CARGO_TARGET_DIR=~/.cache/dwell-target            # only when the repository is on NTFS
cargo run -p dwell-server -- migrate
cargo run -p dwell-server -- create-app "My app" web,desktop Asia/Kolkata   # prints the key
cargo run -p dwell-server -- intake                      # http://127.0.0.1:18080
cargo run -p dwell-server -- writer
```

## The whole product

```sh
cp .env.example .env   # once, then set both passwords
docker compose -f docker-compose.local.yml up -d --build --wait
./deploy/test.sh       # sends events while parts are stopped, and counts them
docker compose -f docker-compose.local.yml down          # add -v to delete the data too
```

## A real installation

1. Copy `.env.example` to `.env` in the repository root and set both passwords.
2. Run `./server/scripts/fetch.sh` for the location database. Without it Dwell works and no places are known.
3. Run `docker compose up -d --wait`.
4. Add an app: `docker compose run --rm migrate create-app "My app" web,android Europe/Berlin`.

Dwell listens on this computer only and speaks HTTP. Put a proxy with HTTPS in front of it. If that proxy has a public address, add it to `TRUSTED_PROXIES`, otherwise places are those of the proxy. nginx limits requests for each address it sees, so behind such a proxy all visitors share one limit. HTTPS inside Dwell is an open decision in [TODO](../development/TODO.md).

Changing `POSTGRES_PASSWORD` in `.env` later does not change it in an existing database.

## Settings of the program

| Variable | Default | For |
| --- | --- | --- |
| `DATABASE_URL` | the local databases | all |
| `CLICKHOUSE_URL`, `CLICKHOUSE_USER`, `CLICKHOUSE_PASSWORD` | the local databases | `migrate`, `writer` |
| `VALKEY_URL` | the local databases | `intake`, `writer` |
| `LISTEN` | `127.0.0.1:18080` | `intake` |
| `TRUSTED_PROXIES` | `127.0.0.0/8` | `intake`: networks whose `X-Forwarded-For` is believed |
| `LOCATION_FILE` | `server/data/city.mmdb` | `intake` |
| `MAX_ACTIVE` | `1000` | `intake`: requests handled at once, for each copy |

## Rules

- **No addresses in logs.** nginx writes the visitor's address into each error line, so its error log is off apart from failures at start. Look at the status codes in the access log and at the logs of the services.
- **Valkey** saves always and never evicts. When `QUEUE_MEMORY` is full, the intake answers 503 and the apps keep their events.
- **A new service** is one more command in `server/src/main.rs`, one more block in `docker-compose.yml` and one `location` in `nginx/nginx.conf`.
- **A migration file** that was released is never changed. Add a new one in `server/migrations/`. ClickHouse files must also be added to the list in `server/src/migrate.rs`, and every statement in them must be safe to repeat.
