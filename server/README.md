# Dwell server

Rust, AGPL-3.0-only. One program that is started once for each service. How to run it: [deploy/README.md](../deploy/README.md).

| Path | Holds |
| --- | --- |
| `src/main.rs` | The commands: `migrate`, `create-app`, `invite-owner`, `reset-second-factor`, `admin`, `intake`, `writer` |
| `src/intake/` | HTTP, limits, receipt; `check.rs` turns events into rows |
| `src/queue.rs` | The Valkey stream between the intake and the writer |
| `src/writer.rs` | Queue to ClickHouse |
| `src/admin/` | Team sign-in, second factor, roles, login services, apps and keys |
| `src/secret.rs` | Tokens, and encryption of stored credentials |
| `src/totp.rs` | Codes of an authenticator app |
| `src/login.rs`, `src/admin/logins.rs` | Tokens of an app's login service: the check, and the settings with the keys |
| `src/apps.rs` | Apps and keys |
| `src/location/` | The visitor's address behind proxies, and address to place |
| `migrations/` | Tables of PostgreSQL and ClickHouse |

The format of a request is in [contract/README.md](../contract/README.md).

```sh
./server/scripts/test.sh                              # downloads about 60 MB once into server/data/, then tests
cargo run -p dwell-server --example locate -- 128.32.1.1
./deploy/test.sh                                      # the whole product, with parts stopped
```

Accuracy results: [11-location.md](../development/docs/11-location.md). Pages that show places must link to [DB-IP](https://db-ip.com) (CC BY 4.0).
