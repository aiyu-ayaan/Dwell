//! The Valkey stream between the intake and the writer. One entry is one batch.
use crate::settings;
use redis::aio::{ConnectionManager, ConnectionManagerConfig};
use std::time::Duration;

pub const STREAM: &str = "events";
/// The field that holds one JSON row per line.
pub const ROWS: &str = "rows";
/// The same for links between visitors and people.
pub const LINKS: &str = "links";

/// Connects at the first use, so a service starts while Valkey is down.
pub fn manager() -> redis::RedisResult<ConnectionManager> {
    let config = ConnectionManagerConfig::new().set_connection_timeout(Some(Duration::from_secs(2))).set_response_timeout(Some(Duration::from_secs(3))).set_max_delay(Duration::from_secs(1));
    redis::Client::open(settings::valkey_url())?.get_connection_manager_lazy(config)
}
