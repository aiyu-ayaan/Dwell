//! Simulated devices. Each has its own queue file and follows the retry rules, with waiting times 50 times shorter.
//!   devices run <run-name> <devices> <events/s in total> <seconds>
//!   devices herd <run-name> <devices> <spread seconds>
//!   devices proxy            127.0.0.1:18081, POST /mode/{ok|portal|lose-receipt}
use dwell_phase0::{Batch, Event, Queue, Receipt};
use rand::Rng;
use std::{sync::{Arc, atomic::{AtomicU64, Ordering::Relaxed}}, time::{Duration, Instant, SystemTime, UNIX_EPOCH}};
use uuid::Uuid;

#[derive(Default)]
struct Totals { created: AtomicU64, confirmed: AtomicU64, left: AtomicU64, dropped: AtomicU64, tries: AtomicU64, no_receipt: AtomicU64, busy: AtomicU64 }

fn now() -> i64 { SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() as i64 }
fn url() -> String { std::env::var("URL").unwrap_or("http://127.0.0.1:18080".into()) }

enum Sent { Confirmed(usize), Wait(Duration), Failed }

async fn send(http: &reqwest::Client, url: &str, events: Vec<Event>, t: &Totals) -> Sent {
    t.tries.fetch_add(1, Relaxed);
    let batch = Batch { batch: Uuid::new_v4(), sent_at: now(), events };
    let Ok(r) = http.post(format!("{url}/v1/batch")).header("x-app-key", "app_test").json(&batch).send().await else { return Sent::Failed };
    if r.status() == 503 {
        t.busy.fetch_add(1, Relaxed);
        let s = r.headers().get("retry-after").and_then(|v| v.to_str().ok()?.parse::<u64>().ok());
        return Sent::Wait(Duration::from_secs(s.unwrap_or(1)));
    }
    match r.json::<Receipt>().await {
        Ok(receipt) if receipt.batch == batch.batch => Sent::Confirmed(receipt.accepted),
        _ => { t.no_receipt.fetch_add(1, Relaxed); Sent::Failed }
    }
}

async fn device(dir: std::path::PathBuf, run: String, per_second: f64, seconds: u64, http: reqwest::Client, t: Arc<Totals>) {
    let visitor = Uuid::new_v4();
    let mut queue = Queue::open(&dir.join(visitor.to_string()), 10 << 20).unwrap();
    let (start, url) = (Instant::now(), url());
    let gap = Duration::from_secs_f64(1.0 / per_second);
    let mut next_event = start + gap.mul_f64(rand::random());
    let mut next_send = start + Duration::from_secs(1).mul_f64(rand::random());
    let mut wait = Duration::from_millis(200);
    loop {
        let creating = start.elapsed().as_secs() < seconds;
        while creating && next_event <= Instant::now() {
            queue.push(Event { event_id: Uuid::now_v7(), ts: now(), visitor, name: run.clone() }).unwrap();
            t.created.fetch_add(1, Relaxed);
            next_event += gap;
        }
        if !creating && (queue.is_empty() || start.elapsed().as_secs() > seconds + 40) { break }
        if next_send <= Instant::now() && !queue.is_empty() {
            let pause = match send(&http, &url, queue.next_batch(20), &t).await {
                Sent::Confirmed(n) => { queue.remove_first(n).unwrap(); t.confirmed.fetch_add(n as u64, Relaxed); wait = Duration::from_millis(200); Duration::from_millis(100) }
                Sent::Wait(d) => d.mul_f64(1.0 + rand::random::<f64>()),
                Sent::Failed => { let p = wait.mul_f64(0.5 + rand::random::<f64>()); wait = (wait * 2).min(Duration::from_secs(5)); p }
            };
            next_send = Instant::now() + pause;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    t.left.fetch_add(queue.len() as u64, Relaxed);
    t.dropped.fetch_add(queue.dropped, Relaxed);
}

async fn herd(run: String, spread: f64, http: reqwest::Client, t: Arc<Totals>) {
    let (visitor, url) = (Uuid::new_v4(), url());
    let events: Vec<_> = (0..20).map(|_| Event { event_id: Uuid::now_v7(), ts: now(), visitor, name: run.clone() }).collect();
    t.created.fetch_add(20, Relaxed);
    let delay = rand::rng().random_range(0.0..=spread);
    tokio::time::sleep(Duration::from_secs_f64(delay)).await;
    let mut wait = Duration::from_millis(500);
    loop {
        match send(&http, &url, events.clone(), &t).await {
            Sent::Confirmed(n) => { t.confirmed.fetch_add(n as u64, Relaxed); return }
            Sent::Wait(d) => tokio::time::sleep(d.mul_f64(1.0 + rand::random::<f64>())).await,
            Sent::Failed => { tokio::time::sleep(wait.mul_f64(0.5 + rand::random::<f64>())).await; wait = (wait * 2).min(Duration::from_secs(5)) }
        }
    }
}

async fn proxy() {
    use axum::{Router, body::Bytes, extract::{Path, State}, http::{HeaderMap, StatusCode}, response::{Html, IntoResponse, Response}, routing::post};
    type Shared = Arc<(tokio::sync::RwLock<String>, reqwest::Client)>;
    async fn forward(State(s): State<Shared>, headers: HeaderMap, body: Bytes) -> Response {
        let mode = s.0.read().await.clone();
        if mode == "portal" { return Html("<html>Welcome to Hotel Wi-Fi. Please sign in.</html>").into_response() }
        let key = headers.get("x-app-key").cloned().unwrap();
        let Ok(r) = s.1.post(format!("{}/v1/batch", url())).header("x-app-key", key).header("content-type", "application/json").body(body).send().await else { return StatusCode::BAD_GATEWAY.into_response() };
        let (status, text) = (r.status().as_u16(), r.text().await.unwrap_or_default());
        // Dwell has saved the batch, but the device never hears about it.
        if mode == "lose-receipt" { return StatusCode::GATEWAY_TIMEOUT.into_response() }
        (StatusCode::from_u16(status).unwrap(), text).into_response()
    }
    let shared: Shared = Arc::new(("ok".to_string().into(), reqwest::Client::new()));
    let app = Router::new().route("/v1/batch", post(forward))
        .route("/mode/{m}", post(|State(s): State<Shared>, Path(m): Path<String>| async move { *s.0.write().await = m; }))
        .with_state(shared);
    axum::serve(tokio::net::TcpListener::bind("127.0.0.1:18081").await.unwrap(), app).await.unwrap();
}

#[tokio::main]
async fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a[1] == "proxy" { return proxy().await }
    let (run, n) = (a[2].clone(), a[3].parse::<usize>().unwrap());
    // Several local addresses, because one address has only about 28,000 ports.
    let https: Vec<_> = (2..10).map(|i| reqwest::Client::builder().timeout(Duration::from_secs(5)).pool_max_idle_per_host(200)
        .local_address(std::net::IpAddr::from([127, 0, 0, i])).build().unwrap()).collect();
    let (t, start) = (Arc::new(Totals::default()), Instant::now());
    let dir = std::env::temp_dir().join(format!("dwell-devices-{}", Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let tasks: Vec<_> = (0..n).map(|i| match a[1].as_str() {
        "run" => tokio::spawn(device(dir.clone(), run.clone(), a[4].parse::<f64>().unwrap() / n as f64, a[5].parse().unwrap(), https[i % 8].clone(), t.clone())),
        _ => tokio::spawn(herd(run.clone(), a[4].parse().unwrap(), https[i % 8].clone(), t.clone())),
    }).collect();
    futures::future::join_all(tasks).await.into_iter().for_each(|r| r.unwrap());
    std::fs::remove_dir_all(&dir).unwrap();
    let g = |x: &AtomicU64| x.load(Relaxed);
    println!("{run}: created={} confirmed={} left={} dropped={} tries={} not-a-receipt={} busy={} seconds={:.1}",
        g(&t.created), g(&t.confirmed), g(&t.left), g(&t.dropped), g(&t.tries), g(&t.no_receipt), g(&t.busy), start.elapsed().as_secs_f64());
}
