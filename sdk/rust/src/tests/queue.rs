use dwell_contract::Event;
use crate::queue::Queue;
use std::collections::HashSet;

fn event(i: i64) -> Event {
    Event { event_id: uuid::Uuid::now_v7(), ts: i, visitor: uuid::Uuid::nil(), session: uuid::Uuid::nil(), name: "x".into(), version: "1".into(), props: Default::default() }
}
fn path(name: &str) -> std::path::PathBuf { super::folder(name).join("events") }
fn ids(events: &[Event]) -> HashSet<uuid::Uuid> { events.iter().map(|e| e.event_id).collect() }

#[test]
fn survives_restart_at_every_cut() {
    let p = path("cut");
    let mut q = Queue::open(&p, 1 << 20).unwrap();
    for i in 0..5 { q.push(event(i), 0); }
    drop(q);
    let whole = std::fs::read(&p).unwrap();
    let record = whole.len() / 5;
    // The app dies after writing any number of bytes.
    for cut in 0..=whole.len() {
        std::fs::write(&p, &whole[..cut]).unwrap();
        let mut q = Queue::open(&p, 1 << 20).unwrap();
        assert_eq!(q.len(), cut / record, "cut at {cut}");
        q.push(event(99), 0);
        drop(q);
        let q = Queue::open(&p, 1 << 20).unwrap();
        assert_eq!(q.len(), cut / record + 1);
        assert_eq!(q.next_batch(9).last().unwrap().ts, 99);
    }
}

#[test]
fn full_queue_drops_oldest_and_counts() {
    let p = path("full");
    let mut q = Queue::open(&p, 2_000).unwrap();
    for i in 0..100 { q.push(event(i + 1000), 0); }
    assert_eq!(q.len() as u64 + q.dropped, 100);
    assert!(q.dropped > 0);
    assert_eq!(q.next_batch(1)[0].ts, 1000 + q.dropped as i64);
    assert!(std::fs::metadata(&p).unwrap().len() <= 2_000);
}

#[test]
fn removes_only_what_was_confirmed() {
    let p = path("rm");
    let mut q = Queue::open(&p, 1 << 20).unwrap();
    for i in 0..10 { q.push(event(i), 0); }
    q.confirm(&ids(&q.next_batch(4)));
    q.push(event(10), 0);
    drop(q);
    let q = Queue::open(&p, 1 << 20).unwrap();
    assert_eq!(q.next_batch(99).iter().map(|e| e.ts).collect::<Vec<_>>(), (4..=10).collect::<Vec<_>>());
}

#[test]
fn a_drop_during_sending_does_not_delete_unsent_events() {
    let p = path("inflight");
    let mut q = Queue::open(&p, 2_000).unwrap();
    let mut i = 0;
    while q.dropped == 0 { q.push(event(1000 + i), 0); i += 1; }
    let sent = q.next_batch(2);
    q.push(event(1000 + i), 0); // the full queue drops the oldest, which is on the way
    let unsent = q.len() - 1;
    q.confirm(&ids(&sent));
    assert_eq!(q.len(), unsent);
    assert_eq!(q.next_batch(1)[0].ts, sent[1].ts + 1);
}

#[test]
fn a_cut_after_a_receipt_brings_back_no_wrong_events() {
    let p = path("mark");
    let mut q = Queue::open(&p, 1 << 20).unwrap();
    for i in 0..5 { q.push(event(i), 0); }
    let all = std::fs::metadata(&p).unwrap().len() as usize;
    q.confirm(&ids(&q.next_batch(3)));
    drop(q);
    let whole = std::fs::read(&p).unwrap();
    assert!(whole.len() < all + 20, "a receipt does not write everything again");
    for cut in all..=whole.len() {
        std::fs::write(&p, &whole[..cut]).unwrap();
        // Cut off, the events are sent once more, and repeats count once.
        assert_eq!(Queue::open(&p, 1 << 20).unwrap().next_batch(1)[0].ts, if cut == whole.len() { 3 } else { 0 });
    }
}

#[test]
fn sent_events_do_not_fill_the_file() {
    let p = path("dead");
    let mut q = Queue::open(&p, 5_000).unwrap();
    for i in 0..500 {
        q.push(event(i), 0);
        q.push(event(i), 0);
        q.confirm(&ids(&q.next_batch(if i < 9 { 1 } else { 2 })));
        assert!(std::fs::metadata(&p).unwrap().len() <= 5_000);
    }
    assert_eq!((q.len(), q.dropped), (9, 0));
    drop(q);
    assert_eq!(Queue::open(&p, 5_000).unwrap().len(), 9);
}

#[test]
fn a_storage_that_fails_does_not_lose_the_running_app() {
    let p = path("gone");
    let mut q = Queue::open(&p, 2_000).unwrap();
    std::fs::remove_dir_all(p.parent().unwrap()).unwrap();
    for i in 0..100 { q.push(event(1000 + i), 0); }
    assert!(!q.on_disk() && q.problem.is_some());
    assert_eq!(q.len() as u64 + q.dropped, 100);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    q.confirm(&ids(&q.next_batch(1)));
    assert!(q.on_disk() && q.problem.is_none(), "it comes back with the storage");
    let left = q.len();
    drop(q);
    assert_eq!(Queue::open(&p, 2_000).unwrap().len(), left);
}
