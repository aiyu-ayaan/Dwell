//! Prototype intake: HTTP -> Valkey stream -> ClickHouse. Answers go to PostgreSQL directly.
mod answers;
mod intake;
mod writer;

use axum::{Router, extract::State, http::StatusCode, response::{IntoResponse, Response}, routing::{get, post}};
use redis::aio::ConnectionManager;
use std::sync::{Arc, atomic::{AtomicU64, Ordering::Relaxed}};

const STREAM: &str = "events";

struct App { valkey: ConnectionManager, waiting: AtomicU64, busy: AtomicU64, active: AtomicU64, intake: AtomicU64 }

fn env(name: &str, default: &str) -> String { std::env::var(name).unwrap_or_else(|_| default.into()) }

fn later(seconds: u64) -> Response {
    (StatusCode::SERVICE_UNAVAILABLE, [("retry-after", seconds.to_string())]).into_response()
}

#[tokio::main]
async fn main() {
    let client = redis::Client::open(env("VALKEY", "redis://127.0.0.1:16379")).unwrap();
    let app = Arc::new(App { valkey: client.get_connection_manager().await.expect("valkey"), waiting: 0.into(), busy: 0.into(), active: 0.into(), intake: 0.into() });
    tokio::spawn(writer::writer(app.clone(), client, env("CLICKHOUSE", "http://127.0.0.1:18123")));
    let stats = |State(a): State<Arc<App>>| async move { format!("waiting={} busy={} intake={}", a.waiting.load(Relaxed), a.busy.load(Relaxed), a.intake.load(Relaxed)) };
    let routes = Router::new().route("/v1/batch", post(intake::batch).layer(axum::middleware::from_fn_with_state(app.clone(), intake::admit))).route("/v1/answers", post(answers::answer)).route("/stats", get(stats)).with_state(app);
    let listener = tokio::net::TcpListener::bind(env("LISTEN", "127.0.0.1:18080")).await.unwrap();
    axum::serve(listener, routes).await.unwrap();
}
