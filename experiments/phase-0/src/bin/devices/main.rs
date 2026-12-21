//! Simulated devices. Each has its own queue file and follows the retry rules, with waiting times 50 times shorter.
//!   devices run <run-name> <devices> <events/s in total> <seconds>
//!   devices herd <run-name> <devices> <spread seconds>
//!   devices proxy            127.0.0.1:18081, POST /mode/{ok|portal|lose-receipt}
mod device;
mod herd;
mod proxy;
mod send;

use std::{sync::{Arc, atomic::{AtomicU64, Ordering::Relaxed}}, time::{Duration, Instant, SystemTime, UNIX_EPOCH}};
use uuid::Uuid;

#[derive(Default)]
struct Totals { created: AtomicU64, confirmed: AtomicU64, left: AtomicU64, dropped: AtomicU64, tries: AtomicU64, no_receipt: AtomicU64, busy: AtomicU64 }

fn now() -> i64 { SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() as i64 }
fn url() -> String { std::env::var("URL").unwrap_or("http://127.0.0.1:18080".into()) }

#[tokio::main]
async fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a[1] == "proxy" { return proxy::proxy().await }
    let (run, n) = (a[2].clone(), a[3].parse::<usize>().unwrap());
    // Several local addresses, because one address has only about 28,000 ports.
    let https: Vec<_> = (2..10).map(|i| reqwest::Client::builder().timeout(Duration::from_secs(5)).pool_max_idle_per_host(200)
        .local_address(std::net::IpAddr::from([127, 0, 0, i])).build().unwrap()).collect();
    let (t, start) = (Arc::new(Totals::default()), Instant::now());
    let dir = std::env::temp_dir().join(format!("dwell-devices-{}", Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let tasks: Vec<_> = (0..n).map(|i| match a[1].as_str() {
        "run" => tokio::spawn(device::device(dir.clone(), run.clone(), a[4].parse::<f64>().unwrap() / n as f64, a[5].parse().unwrap(), https[i % 8].clone(), t.clone())),
        _ => tokio::spawn(herd::herd(run.clone(), a[4].parse().unwrap(), https[i % 8].clone(), t.clone())),
    }).collect();
    futures::future::join_all(tasks).await.into_iter().for_each(|r| r.unwrap());
    std::fs::remove_dir_all(&dir).unwrap();
    let g = |x: &AtomicU64| x.load(Relaxed);
    println!("{run}: created={} confirmed={} left={} dropped={} tries={} not-a-receipt={} busy={} seconds={:.1}",
        g(&t.created), g(&t.confirmed), g(&t.left), g(&t.dropped), g(&t.tries), g(&t.no_receipt), g(&t.busy), start.elapsed().as_secs_f64());
}
