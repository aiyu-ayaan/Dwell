use dwell_contract::Event;
use dwell::queue::Queue;

fn event(i: i64) -> Event {
    Event { event_id: uuid::Uuid::now_v7(), ts: i, visitor: uuid::Uuid::nil(), session: uuid::Uuid::nil(), name: "x".into(), version: "1".into(), props: Default::default() }
}
fn path(name: &str) -> std::path::PathBuf {
    let p = std::env::temp_dir().join(format!("dwell-{name}-{}", uuid::Uuid::new_v4()));
    let _ = std::fs::remove_file(&p);
    p
}

#[test]
fn survives_restart_at_every_cut() {
    let p = path("cut");
    let mut q = Queue::open(&p, 1 << 20).unwrap();
    for i in 0..5 { q.push(event(i)).unwrap(); }
    drop(q);
    let whole = std::fs::read(&p).unwrap();
    let record = whole.len() / 5;
    // The app dies after writing any number of bytes.
    for cut in 0..=whole.len() {
        std::fs::write(&p, &whole[..cut]).unwrap();
        let mut q = Queue::open(&p, 1 << 20).unwrap();
        assert_eq!(q.len(), cut / record, "cut at {cut}");
        q.push(event(99)).unwrap();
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
    for i in 0..100 { q.push(event(i + 1000)).unwrap(); }
    assert_eq!(q.len() as u64 + q.dropped, 100);
    assert!(q.dropped > 0);
    assert_eq!(q.next_batch(1)[0].ts, 1000 + q.dropped as i64);
    assert!(std::fs::metadata(&p).unwrap().len() <= 2_000);
}

#[test]
fn removes_only_what_was_confirmed() {
    let p = path("rm");
    let mut q = Queue::open(&p, 1 << 20).unwrap();
    for i in 0..10 { q.push(event(i)).unwrap(); }
    q.confirm(&q.next_batch(4)).unwrap();
    q.push(event(10)).unwrap();
    drop(q);
    let q = Queue::open(&p, 1 << 20).unwrap();
    assert_eq!(q.next_batch(99).iter().map(|e| e.ts).collect::<Vec<_>>(), (4..=10).collect::<Vec<_>>());
}

#[test]
fn a_drop_during_sending_does_not_delete_unsent_events() {
    let p = path("inflight");
    let mut q = Queue::open(&p, 2_000).unwrap();
    let mut i = 0;
    while q.dropped == 0 { q.push(event(1000 + i)).unwrap(); i += 1; }
    let sent = q.next_batch(2);
    q.push(event(1000 + i)).unwrap(); // the full queue drops the oldest, which is on the way
    let unsent = q.len() - 1;
    q.confirm(&sent).unwrap();
    assert_eq!(q.len(), unsent);
    assert_eq!(q.next_batch(1)[0].ts, sent[1].ts + 1);
}
