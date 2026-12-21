//! Prototype intake: HTTP -> Valkey stream -> ClickHouse. Answers go to PostgreSQL directly.
use axum::{Json, Router, extract::State, http::{HeaderMap, StatusCode}, response::{IntoResponse, Response}, routing::{get, post}};
use dwell_phase0::{Batch, Receipt};
use redis::{AsyncCommands, aio::ConnectionManager, streams::{StreamReadOptions, StreamReadReply}};
use std::{sync::{Arc, atomic::{AtomicU64, Ordering::Relaxed}}, time::Duration};

const STREAM: &str = "events";
const MAX_WAITING: u64 = 200_000; // batches

struct App { valkey: ConnectionManager, waiting: AtomicU64, busy: AtomicU64, active: AtomicU64, intake: AtomicU64 }

fn env(name: &str, default: &str) -> String { std::env::var(name).unwrap_or_else(|_| default.into()) }

fn later(seconds: u64) -> Response {
    (StatusCode::SERVICE_UNAVAILABLE, [("retry-after", seconds.to_string())]).into_response()
}

async fn batch(State(app): State<Arc<App>>, headers: HeaderMap, Json(batch): Json<Batch>) -> Response {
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
async fn admit(State(app): State<Arc<App>>, request: axum::extract::Request, next: axum::middleware::Next) -> Response {
    struct Active<'a>(&'a AtomicU64);
    impl Drop for Active<'_> { fn drop(&mut self) { self.0.fetch_sub(1, Relaxed); } }
    let limit = MAX_ACTIVE.get_or_init(|| env("MAX_ACTIVE", "1000").parse().unwrap());
    let before = app.active.fetch_add(1, Relaxed);
    let _active = Active(&app.active);
    if before >= *limit { app.busy.fetch_add(1, Relaxed); return later(5) }
    next.run(request).await
}
static MAX_ACTIVE: std::sync::OnceLock<u64> = std::sync::OnceLock::new();

async fn answer(body: String) -> Response {
    let save = async {
        let (client, conn) = tokio_postgres::connect(&env("PG", "host=127.0.0.1 port=15432 user=postgres password=phase0 dbname=dwell connect_timeout=2"), tokio_postgres::NoTls).await?;
        tokio::spawn(conn);
        client.execute("INSERT INTO answers (body) VALUES ($1)", &[&body]).await
    };
    match tokio::time::timeout(Duration::from_secs(3), save).await { Ok(Ok(_)) => "saved".into_response(), _ => later(1) }
}

/// Moves batches to ClickHouse and removes them from the queue only after ClickHouse confirmed.
async fn writer(app: Arc<App>, client: redis::Client, ch: String) {
    let http = reqwest::Client::new();
    let url = format!("{ch}/?database=dwell&query=INSERT%20INTO%20events%20(project,name,ts,corrected,event_id,visitor,platform)%20FORMAT%20JSONEachRow");
    loop {
        let run = async {
            let mut c = client.get_multiplexed_async_connection_with_config(&redis::AsyncConnectionConfig::new().set_response_timeout(Some(Duration::from_secs(10)))).await?;
            let _: Result<(), _> = c.xgroup_create_mkstream(STREAM, "writer", "0").await;
            let mut from = "0"; // first the batches read before a crash, then new ones
            loop {
                let opts = StreamReadOptions::default().group("writer", "one").count(500).block(500);
                let reply: Option<StreamReadReply> = c.xread_options(&[STREAM], &[from], &opts).await?;
                app.waiting.store(c.xlen(STREAM).await?, Relaxed);
                let ids: Vec<_> = reply.into_iter().flat_map(|r| r.keys).flat_map(|k| k.ids).collect();
                if ids.is_empty() { from = ">"; continue }
                let body = ids.iter().filter_map(|i| i.get::<String>("rows")).collect::<Vec<_>>().join("\n");
                let saved = http.post(&url).body(body).timeout(Duration::from_secs(20)).send().await.is_ok_and(|r| r.status().is_success());
                if !saved { from = "0"; tokio::time::sleep(Duration::from_millis(300)).await; continue }
                let names: Vec<_> = ids.iter().map(|i| i.id.as_str()).collect();
                let _: () = redis::pipe().atomic().xack(STREAM, "writer", &names).ignore().xdel(STREAM, &names).ignore().query_async(&mut c).await?;
            }
        };
        let result: redis::RedisResult<()> = run.await;
        if let Err(e) = result { eprintln!("writer: {e}") }
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
}

#[tokio::main]
async fn main() {
    let client = redis::Client::open(env("VALKEY", "redis://127.0.0.1:16379")).unwrap();
    let app = Arc::new(App { valkey: client.get_connection_manager().await.expect("valkey"), waiting: 0.into(), busy: 0.into(), active: 0.into(), intake: 0.into() });
    tokio::spawn(writer(app.clone(), client, env("CLICKHOUSE", "http://127.0.0.1:18123")));
    let stats = |State(a): State<Arc<App>>| async move { format!("waiting={} busy={} intake={}", a.waiting.load(Relaxed), a.busy.load(Relaxed), a.intake.load(Relaxed)) };
    let routes = Router::new().route("/v1/batch", post(batch).layer(axum::middleware::from_fn_with_state(app.clone(), admit))).route("/v1/answers", post(answer)).route("/stats", get(stats)).with_state(app);
    let listener = tokio::net::TcpListener::bind(env("LISTEN", "127.0.0.1:18080")).await.unwrap();
    axum::serve(listener, routes).await.unwrap();
}
