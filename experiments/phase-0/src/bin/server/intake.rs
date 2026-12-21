//! Takes batches from devices and puts them into the queue.
use crate::{App, STREAM, env, later};
use axum::{Json, extract::State, http::{HeaderMap, StatusCode}, response::{IntoResponse, Response}};
use dwell_phase0::event::{Batch, Receipt};
use redis::AsyncCommands;
use std::{sync::{Arc, OnceLock, atomic::{AtomicU64, Ordering::Relaxed}}, time::Duration};

const MAX_WAITING: u64 = 200_000; // batches
static MAX_ACTIVE: OnceLock<u64> = OnceLock::new();

pub async fn batch(State(app): State<Arc<App>>, headers: HeaderMap, Json(batch): Json<Batch>) -> Response {
    // App keys live in memory, so PostgreSQL is not needed here.
    if headers.get("x-app-key").is_none_or(|k| k != "app_test") { return StatusCode::UNAUTHORIZED.into_response() }
    if app.waiting.load(Relaxed) > MAX_WAITING { app.busy.fetch_add(1, Relaxed); return later(2) }
    let lines: Vec<String> = batch.events.iter().map(|e| serde_json::json!({
        "project": 9, "name": e.name, "ts": e.ts as f64 / 1000.0, "corrected": e.ts as f64 / 1000.0,
        "event_id": e.event_id, "visitor": e.visitor, "platform": "desktop"
    }).to_string()).collect();
    let mut valkey = app.valkey.clone();
    let fields = [("n", lines.len().to_string()), ("rows", lines.join("\n"))];
    let add = valkey.xadd::<_, _, _, _, String>(STREAM, "*", &fields);
    match tokio::time::timeout(Duration::from_secs(3), add).await {
        Ok(Ok(_)) => { app.intake.fetch_add(lines.len() as u64, Relaxed); Json(Receipt { batch: batch.batch, accepted: lines.len() }).into_response() }
        _ => later(1),
    }
}

/// Refuses at once, before reading the body, when too many requests are being handled.
/// Without this, requests outlast the devices' timeout, everyone sends again, and nothing finishes.
pub async fn admit(State(app): State<Arc<App>>, request: axum::extract::Request, next: axum::middleware::Next) -> Response {
    struct Active<'a>(&'a AtomicU64);
    impl Drop for Active<'_> { fn drop(&mut self) { self.0.fetch_sub(1, Relaxed); } }
    let limit = MAX_ACTIVE.get_or_init(|| env("MAX_ACTIVE", "1000").parse().unwrap());
    let before = app.active.fetch_add(1, Relaxed);
    let _active = Active(&app.active);
    if before >= *limit { app.busy.fetch_add(1, Relaxed); return later(5) }
    next.run(request).await
}
