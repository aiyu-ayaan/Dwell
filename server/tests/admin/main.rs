//! The admin API against a real PostgreSQL and Valkey. Needs docker-compose.local.db.yml. Each test has its own database.
mod access;
mod pages;
mod password;
mod providers;
mod setup;
