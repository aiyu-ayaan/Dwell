//! One of many devices that come back at the same time after an outage.
use crate::{Totals, now, send::{Sent, send}, url};
use dwell_phase0::event::Event;
use rand::Rng;
use std::{sync::{Arc, atomic::Ordering::Relaxed}, time::Duration};
use uuid::Uuid;

pub async fn herd(run: String, spread: f64, http: reqwest::Client, t: Arc<Totals>) {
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
