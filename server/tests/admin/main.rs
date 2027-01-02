//! The admin API against a real PostgreSQL, Valkey and ClickHouse. Needs docker-compose.local.db.yml. Each test has its own database.
mod access;
mod builds;
mod channels;
mod accounts;
mod logins;
mod mcp;
mod pages;
mod privacy;
mod product;
mod factor;
mod password;
mod providers;
mod reports;
mod setup;
