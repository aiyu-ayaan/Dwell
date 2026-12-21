//! One device that creates events, keeps them in a file and sends them.
use crate::{Totals, now, send::{Sent, send}, url};
use dwell_phase0::{event::Event, queue::Queue};
use std::{sync::{Arc, atomic::Ordering::Relaxed}, time::{Duration, Instant}};
use uuid::Uuid;

pub async fn device(dir: std::path::PathBuf, run: String, per_second: f64, seconds: u64, http: reqwest::Client, t: Arc<Totals>) {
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
