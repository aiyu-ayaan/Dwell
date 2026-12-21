//! The format between apps and the server. MIT, shared by the server and the Rust SDK.
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Event {
    pub event_id: uuid::Uuid,
    /// Milliseconds since 1970 on the device clock. Never changes on a retry.
    pub ts: i64,
    pub visitor: uuid::Uuid,
    pub name: String,
}

#[derive(Serialize, Deserialize)]
pub struct Batch {
    pub batch: uuid::Uuid,
    pub sent_at: i64,
    pub events: Vec<Event>,
}

/// The server's answer. Only an answer that names the batch lets a device delete events.
#[derive(Serialize, Deserialize, Debug)]
pub struct Receipt {
    pub batch: uuid::Uuid,
    pub accepted: usize,
}
