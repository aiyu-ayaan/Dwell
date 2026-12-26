//! Dwell server: one program, started once for each service. See main.rs for the commands.
pub mod admin;
pub mod apps;
pub mod builds;
pub mod clickhouse;
pub mod consent;
pub mod controls;
pub mod deletion;
pub mod identity;
pub mod intake;
pub mod location;
pub mod login;
pub mod migrate;
pub mod queue;
pub mod secret;
pub mod settings;
pub mod totp;
pub mod writer;
