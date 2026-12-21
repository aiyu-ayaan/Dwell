//! Throwaway prototype for phase 0: the device queue from development/docs/07-client-libraries.md.
use serde::{Deserialize, Serialize};
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Event {
    pub event_id: uuid::Uuid,
    /// Milliseconds since 1970 on the device clock. Never changes on a retry.
    pub ts: i64,
    pub visitor: uuid::Uuid,
    pub name: String,
}

#[derive(Serialize, Deserialize)]
pub struct Batch {
    pub batch: uuid::Uuid,
    pub sent_at: i64,
    pub events: Vec<Event>,
}

/// The server's answer. Only an answer that names the batch lets a device delete events.
#[derive(Serialize, Deserialize, Debug)]
pub struct Receipt {
    pub batch: uuid::Uuid,
    pub accepted: usize,
}

/// Append-only file: [length u32][crc32 u32][JSON event], repeated.
pub struct Queue {
    file: File,
    max_bytes: u64,
    waiting: Vec<(Event, u64)>,
    pub dropped: u64,
}

impl Queue {
    pub fn open(path: &Path, max_bytes: u64) -> std::io::Result<Self> {
        let mut file = OpenOptions::new().read(true).write(true).create(true).truncate(false).open(path)?;
        let mut raw = Vec::new();
        file.read_to_end(&mut raw)?;
        let (mut at, mut waiting) = (0usize, Vec::new());
        while let Some(head) = raw.get(at..at + 8) {
            let len = u32::from_le_bytes(head[..4].try_into().unwrap()) as usize;
            let crc = u32::from_le_bytes(head[4..].try_into().unwrap());
            let Some(body) = raw.get(at + 8..at + 8 + len) else { break };
            if crc32fast::hash(body) != crc { break }
            let Ok(event) = serde_json::from_slice(body) else { break };
            at += 8 + len;
            waiting.push((event, 8 + len as u64));
        }
        // A record cut short by a crash is removed, so new records do not follow garbage.
        file.set_len(at as u64)?;
        file.seek(SeekFrom::End(0))?;
        Ok(Self { file, max_bytes, waiting, dropped: 0 })
    }

    pub fn len(&self) -> usize { self.waiting.len() }
    pub fn is_empty(&self) -> bool { self.waiting.is_empty() }

    pub fn push(&mut self, event: Event) -> std::io::Result<()> {
        let body = serde_json::to_vec(&event)?;
        let mut record = Vec::with_capacity(body.len() + 8);
        record.extend((body.len() as u32).to_le_bytes());
        record.extend(crc32fast::hash(&body).to_le_bytes());
        record.extend(&body);
        self.file.write_all(&record)?;
        self.waiting.push((event, record.len() as u64));
        let mut size: u64 = self.waiting.iter().map(|(_, n)| n).sum();
        if size > self.max_bytes {
            let mut cut = 0;
            while size > self.max_bytes { size -= self.waiting[cut].1; cut += 1; }
            self.dropped += cut as u64;
            self.remove_first(cut)?;
        }
        Ok(())
    }

    pub fn next_batch(&self, n: usize) -> Vec<Event> {
        self.waiting.iter().take(n).map(|(e, _)| e.clone()).collect()
    }

    // shortcut: rewrites the whole file, use segments when queues are larger than a few MB
    pub fn remove_first(&mut self, n: usize) -> std::io::Result<()> {
        let bytes: u64 = self.waiting.drain(..n).map(|(_, b)| b).sum();
        self.file.seek(SeekFrom::Start(bytes))?;
        let mut rest = Vec::new();
        self.file.read_to_end(&mut rest)?;
        self.file.seek(SeekFrom::Start(0))?;
        self.file.write_all(&rest)?;
        self.file.set_len(rest.len() as u64)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn event(i: i64) -> Event {
        Event { event_id: uuid::Uuid::now_v7(), ts: i, visitor: uuid::Uuid::nil(), name: "x".into() }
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
        q.remove_first(4).unwrap();
        q.push(event(10)).unwrap();
        drop(q);
        let q = Queue::open(&p, 1 << 20).unwrap();
        assert_eq!(q.next_batch(99).iter().map(|e| e.ts).collect::<Vec<_>>(), (4..=10).collect::<Vec<_>>());
    }
}
