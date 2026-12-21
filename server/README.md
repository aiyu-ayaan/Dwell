# Dwell server

Rust, AGPL-3.0-only. So far only `src/location/`: the visitor's address behind proxies, and address to place. There is no HTTP server yet.

```sh
./server/scripts/test.sh                              # downloads about 60 MB once into server/data/, then tests
cargo run -p dwell-server --example locate -- 128.32.1.1
```

Accuracy results: [11-location.md](../development/docs/11-location.md). Pages that show places must link to [DB-IP](https://db-ip.com) (CC BY 4.0).
