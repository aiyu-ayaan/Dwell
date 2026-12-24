//! The admin API against a real PostgreSQL, Valkey and ClickHouse. Needs docker-compose.local.db.yml. Each test has its own database.
mod access;
mod accounts;
mod logins;
mod pages;
mod privacy;
mod product;
mod password;
mod providers;
mod setup;
