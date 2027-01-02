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

1. Copy `.env.example` to `.env` in the repository root and fill in the first four. Keep a copy of the file outside the server, above all of `DWELL_SECRET_KEY`.
2. Run `./server/scripts/fetch.sh` for the location database. Without it Dwell works and no places are known.
3. Put the certificate in `deploy/certs/` as `cert.pem` (with its chain) and `key.pem`. After renewing it run `docker compose exec nginx nginx -s reload`.
4. Set `DWELL_LISTEN=0.0.0.0:443`, `DWELL_LISTEN_HTTP=0.0.0.0:80` and `DWELL_PUBLIC_URL=https://your.domain`.
5. Run `docker compose up -d --wait`.
6. Run `docker compose run --rm migrate invite-owner you@example.com` and open the link.
7. Let backups run every day, see "Backups".

Without step 4 Dwell listens on this computer only. Another proxy in front must also use HTTPS towards Dwell. If it has a public address, add it to `TRUSTED_PROXIES`, otherwise places are those of the proxy. nginx limits requests for each address it sees, so behind such a proxy all visitors share one limit.

`dwell-server reset-second-factor <email>` takes away the second factor of somebody who lost the phone and the recovery codes, and ends their sessions. It is for the last owner. For others, an owner does it on the team page.

`dwell-server sign-in-key <app id>` makes a new key with which the company's backend says who signed in, as the settings of the app do. The key before stops working. An app that uses Firebase, Auth0, Keycloak or a similar service needs no such key: choose the service in the settings of the app. The `admin` service then reads its public keys, so it needs a way out to the internet; the `intake` needs none.

Changing `POSTGRES_PASSWORD` in `.env` later does not change it in an existing database.

## AI agents

`/mcp` is an MCP server (streamable HTTP). A member makes a token in Settings, AI agents, and adds it to the agent. The screen shows the setup for Claude Code, GitHub Copilot (VS Code and CLI), Antigravity, Cursor and Codex; any other client of streamable HTTP takes the address and the header. For Claude Code:

```bash
claude mcp add --transport http dwell https://your.domain/mcp --header "Authorization: Bearer dwell_agent_..."
```

A token reads, or reads and changes, and never more than its member. It ends when it is removed, when the member is removed, and when their password or second factor changes. Agents can make an app and check its connection. They get no tools for single people's data, the team, sign-in or privacy settings, more keys for an app or deleting apps. What an agent reads, including feedback that users wrote, goes to the company that runs the agent.

## Notifications for new feedback

An owner can add Discord, ntfy or email in Settings, Notifications. Dwell sends a test message first and saves the channel only if it went through.

| Kind | Needs |
| --- | --- |
| Discord | The address of a webhook: in Discord under the settings of the channel, Integrations, Webhooks |
| ntfy | The address of the topic with `https://`, and a token if the topic is protected |
| Email | An SMTP server with TLS: port 465, or another port with STARTTLS |

The `admin` service sends, so it needs a way out to the service. The text of the feedback goes to that service, but never who wrote it, where or on which device. If a service is down, Dwell tries again for a day. The page shows the last error.

An ntfy or mail server in your own network must be in `LOGIN_NETWORKS`.

## Backups

`./deploy/backup.sh` saves PostgreSQL completely and of ClickHouse what is new since the backup before. It runs while Dwell runs. **Nothing runs it by itself.** Once a day is enough, for example with `crontab -e`, as a user that may use Docker:

```sh
15 3 * * * cd /opt/dwell && ./deploy/backup.sh >/dev/null
```

cron sends a mail when something fails, if the server can send mail. `./deploy/restore.sh` without anything behind it shows which backups there are. Look now and then.

- **Where:** in `DWELL_BACKUPS`, `./backups` if it is not set. Give it a folder of its own, better on another disk: ClickHouse becomes the owner of everything in it.
- **Copy it to another place too.** A backup on the same server is lost with the server. Always copy the whole folder, as root and not while a backup runs, for example with `rsync -a --delete`.
- **`.env` is not in it.** Keep a copy somewhere else, not next to the backups, above all of `DWELL_SECRET_KEY`: without it, the stored login services and the keys for sign-ins cannot be opened. The certificate and the settings of nginx are not in it either.
- **They hold personal data** and are not encrypted. Only root and ClickHouse can read the folder. The place you copy it to must be as safe.
- **How long:** each week starts with a complete backup, and the others of that week need the ones before them. So a week is deleted as a whole, when its first backup is `DWELL_BACKUP_DAYS` old, 30 if it is not set, and from 14 to 80: the server keeps the records of deletions for 90 days, and an older backup could bring deleted people back. Old ones are deleted only after a new one is complete. When backups stop, nothing is deleted, also not the data of deleted people.
- **Size:** ClickHouse puts its files together again and again, and rewrites them after people were deleted. What it rewrote counts as new, so a backup can be as large as a complete one. Watch the free space.
- **A backup that failed** is removed and never counted. Never move or rename single ones, because ClickHouse finds the earlier ones by name.
- **Valkey is not saved.** It holds seconds of data.

### Restore

```sh
./deploy/restore.sh                      # shows the backups
./deploy/restore.sh latest               # or the time of one of them
./deploy/restore.sh latest --overwrite   # replaces the data that is there
```

It first checks that every file is as it was written, and refuses to touch a Dwell that has data unless you say `--overwrite`. Then it stops the services, puts both databases back, updates their tables, deletes again who was deleted since that backup, and starts the services. If it fails after the first change, the services stay stopped and no backup runs until you run it again.

Two options are for bad days. `--saved-deletions`: the list of deletions in the database cannot be read any more, so only the saved one is used. `--old`: the backup is older than 85 days, and the server no longer knows everybody who was deleted since.

What came after the backup is lost. That is also true for deletions if the database is lost with everything in it: then only those are repeated that were made before the last run of `backup.sh`, which saves the list in `deletions.jsonl`.

The scripts save and repeat the list of deletions by themselves. It holds hashes, no names. To save it more often than the backups, or for a backup made in another way, before apps can send again:

```sh
docker compose run --rm -T migrate deletions list > deletions.jsonl
docker compose run --rm -T migrate deletions apply < deletions.jsonl   # safe to repeat
```

On a new server, do steps 1 to 4 of "A real installation" with the old `.env`, put the folder of backups back, and run `./deploy/restore.sh latest` instead of step 5.

For `docker-compose.local.yml` put `COMPOSE_FILE=docker-compose.local.yml` in front of both commands. Its backups are in a Docker volume, which `down -v` deletes too.

`./deploy/test-backup.sh` checks all this with an installation of its own, which it destroys and restores.

## A new version

```sh
./deploy/backup.sh
git pull                       # the Compose file, nginx and these scripts belong to the version
docker compose pull
docker compose up -d --wait    # updates the tables first, then replaces the services
docker compose up -d --wait --force-recreate --no-deps nginx clickhouse   # they see a replaced settings file only in a new container
```

Apps keep their events while the services are replaced. To choose the version yourself, set `DWELL_IMAGE=ghcr.io/aiyu-ayaan/dwell-server:<version>` in `.env`. There is no way back to an older version with the new tables: go back to the older files and image, then restore the backup from before.

Versions of the server have tags like `server-v1.2.3` on GitHub, apart from those of the libraries: [docs/releases.md](../docs/releases.md). The image has the names `1.2.3` and `latest`. An alpha or beta has `alpha` or `beta` instead of `latest`, so before the first full version choose one of those. The image holds the server and the admin app, not the location database: that comes from `server/data/` on the server.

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
| `LOGIN_NETWORKS` | none | `admin`: networks besides the public internet in which login services of apps, ntfy and mail servers may be, for example `10.1.2.0/24`. It never reads from others. Their HTTPS certificate must be one that computers trust |
| `ADMIN_FILES` | `admin/dist` | `admin`: folder of the built admin app |
| `LOCATION_FILE` | `server/data/city.mmdb` | `intake` |
| `MAX_ACTIVE` | `1000` | `intake`: requests handled at once, for each copy |

## Rules

- **No addresses in logs.** nginx writes the visitor's address into each error line, so its error log is off apart from failures at start. Look at the status codes in the access log and at the logs of the services.
- **Valkey** saves always and never evicts. When `QUEUE_MEMORY` is full, the intake answers 503 and the apps keep their events.
- **A new service** is one more command in `server/src/main.rs`, one more block in `docker-compose.yml` with a port of its own and one `location` in `nginx/nginx.conf`.
- **A migration file** that was released is never changed. Add a new one in `server/migrations/`. ClickHouse files must also be added to the list in `server/src/migrate.rs`, and every statement in them must be safe to repeat.
