//! Sends one batch and decides what the answer means.
use crate::{Totals, now};
use dwell_phase0::event::{Batch, Event, Receipt};
use std::{sync::atomic::Ordering::Relaxed, time::Duration};
use uuid::Uuid;

pub enum Sent { Confirmed(usize), Wait(Duration), Failed }

pub async fn send(http: &reqwest::Client, url: &str, events: Vec<Event>, t: &Totals) -> Sent {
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
