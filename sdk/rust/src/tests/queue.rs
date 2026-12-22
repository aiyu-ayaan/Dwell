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
    assert!(whole.len() < all + 50, "a receipt does not write everything again");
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

/// Five events, of which the first two were sent, with a receipt in the middle of the file.
fn damaged_app(name: &str) -> (super::fake::App, Vec<u8>) {
    let mut app = super::fake::App::new(name);
    app.consent(true);
    for i in 0..3 { app.track_with("a", crate::props! { "i" => i, "text" => "yyyyyyyy" }); }
    app.core.queue.confirm(&ids(&app.core.queue.next_batch(2)));
    for i in 3..5 { app.track_with("a", crate::props! { "i" => i, "text" => "yyyyyyyy" }); }
    let raw = std::fs::read(app.folder().join("events")).unwrap();
    (app, raw)
}
fn numbers(app: &super::fake::App) -> Vec<i64> {
    app.core.queue.iter().map(|w| { assert!(w.event.name != "a" || w.event.props["text"] == "yyyyyyyy", "a changed event came back"); w.event.props.get("i").map_or(-1, |i| i.as_i64().unwrap()) }).collect()
}

#[test]
fn one_damaged_byte_takes_no_other_event_along_and_is_counted() {
    let (mut app, whole) = damaged_app("byte");
    let file = app.folder().join("events");
    for at in 0..whole.len() {
        { let bit = if at % 2 == 0 { 1 } else { 0x80 };
            app = app.again(super::fake::START);
            app.core.state.dropped = Default::default();
            app.core.save();
            let mut raw = whole.clone();
            raw[at] ^= bit;
            std::fs::write(&file, raw).unwrap();
            app = app.again(super::fake::START);
            app.core.settle();
            let (left, lost) = (numbers(&app), app.status().dropped.invalid);
            let missing = [1, 2, 3, 4].iter().filter(|i| !left.contains(i)).count() as u64;
            assert!(missing <= 1 && lost <= 1 && lost >= missing, "byte {at}: {left:?} left, {lost} counted");
            app = app.again(super::fake::START);
            app.core.settle();
            assert_eq!((numbers(&app), app.status().dropped.invalid), (left, lost), "counted once");
        }
    }
}

#[test]
fn a_damaged_stretch_and_a_record_that_makes_no_sense_are_skipped() {
    let (mut app, whole) = damaged_app("stretch");
    let file = app.folder().join("events");
    // As after a power cut: zeros over everything up to the last event. Then a good checksum over something else.
    let last = whole.windows(11).rposition(|w| w == b"{\"event_id\"").unwrap() - 8;
    let mut raw = vec![0; last];
    raw.extend(&whole[last..]);
    let strange = b"{\"later\":\"version\"}";
    raw.extend((strange.len() as u32).to_le_bytes());
    raw.extend(crc32fast::hash(strange).to_le_bytes());
    raw.extend(strange);
    raw.extend(&whole[last..]);
    app.core.settle();
    std::fs::write(&file, raw).unwrap();
    app = app.again(super::fake::START);
    app.core.settle();
    assert_eq!((numbers(&app), app.status().dropped.invalid), (vec![4, 4], 2));
}

#[test]
fn damage_before_a_receipt_never_makes_it_delete_what_was_not_sent() {
    let p = path("receipt");
    let mut q = Queue::open(&p, 1 << 20).unwrap();
    for i in 0..100 { q.push(event(1000 + i), 0); }
    let record = std::fs::metadata(&p).unwrap().len() as usize / 100;
    q.confirm(&ids(&q.next_batch(50)));
    for i in 100..110 { q.push(event(1000 + i), 0); }
    drop(q);
    let whole = std::fs::read(&p).unwrap();
    let ten = 10 * record..20 * record;
    let mut zeroed = whole.clone();
    zeroed[ten.clone()].fill(0);
    let cut = [&whole[..ten.start], &whole[ten.end..]].concat();
    // Also the event that the receipt names. Then the sent ones go once more, and repeats count once.
    let mut named = whole.clone();
    named[49 * record + 20] ^= 1;
    // Two events that were not sent, and the receipt itself.
    let (mut two, mut receipt) = (whole.clone(), whole.clone());
    for at in [60 * record + 30, 61 * record + 30] { two[at] ^= 1; }
    receipt[100 * record + 20] ^= 1;
    for (raw, first, lost) in [(whole, 50, None), (zeroed, 50, Some(0)), (cut, 50, None), (named, 0, Some(1)), (two, 50, Some(2)), (receipt, 0, Some(1))] {
        std::fs::write(&p, raw).unwrap();
        let q = Queue::open(&p, 1 << 20).unwrap();
        let left: Vec<_> = q.iter().map(|w| w.event.ts - 1000).collect();
        assert_eq!((left[0], (50..110).filter(|i| !left.contains(i)).count(), q.damaged), (first, if lost == Some(2) { 2 } else { 0 }, lost));
    }
}
