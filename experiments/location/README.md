# Location experiment

Throwaway code. Question: can Dwell know the country, region and city of a visit from the address of the request, without storing that address?

```sh
export CARGO_TARGET_DIR=/var/tmp/dwell-location-target   # only needed on NTFS
./scripts/test.sh                                        # downloads about 60 MB once, then runs all tests
cargo run --release --bin locate -- 128.32.1.1           # look up one address
```

| Folder | Holds |
| --- | --- |
| `src/address.rs` | Finds the visitor's own address behind proxies, and refuses faked ones |
| `src/place.rs` | Address to place, only as exact as the app asked for, and hiding of small places |
| `tests/` | Address rules, MaxMind's test file with known answers, and 22 real public addresses |
| `data/` | Downloaded databases, not committed |

## Result on 2026-12-21

Database: DB-IP City Lite, December 2026.

- **Country: 22 of 22 right.**
- **City: 14 of 21 right.** Five more named a district of the right city. Two were wrong: Munich became Eisenach, and Brisbane became Melbourne. So the region was right for 19 of 21.
- **Speed:** about 1 million addresses a second on one core, with 125 MB of memory for the database.

The sample is small and uses universities and network offices. Home and mobile connections were not tested and are usually harder. Someone with a VPN appears where the VPN is.

[IP Geolocation by DB-IP](https://db-ip.com), CC BY 4.0. A product that shows these places must show this link.
