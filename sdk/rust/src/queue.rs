//! The events waiting on a device. They survive a crash at any moment.
use dwell_contract::Event;
use std::collections::HashSet;
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

/// Append-only file: [length u32][crc32 u32][JSON event], repeated.
pub struct Queue {
    path: PathBuf,
    file: File,
    max_bytes: u64,
    waiting: Vec<(Event, u64)>,
    pub dropped: u64,
}

impl Queue {
    pub fn open(path: &Path, max_bytes: u64) -> std::io::Result<Self> {
        let mut file = OpenOptions::new().read(true).append(true).create(true).open(path)?;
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
        Ok(Self { path: path.into(), file, max_bytes, waiting, dropped: 0 })
    }

    pub fn len(&self) -> usize { self.waiting.len() }
    pub fn is_empty(&self) -> bool { self.waiting.is_empty() }

    // shortcut: `dropped` is lost on restart, save it before the first release
    pub fn push(&mut self, event: Event) -> std::io::Result<()> {
        let record = record(&event)?;
        self.file.write_all(&record)?;
        self.waiting.push((event, record.len() as u64));
        let mut size: u64 = self.waiting.iter().map(|(_, n)| n).sum();
        if size > self.max_bytes {
            let mut cut = 0;
            while size > self.max_bytes { size -= self.waiting[cut].1; cut += 1; }
            self.dropped += cut as u64;
            self.waiting.drain(..cut);
            self.rewrite()?;
        }
        Ok(())
    }

    pub fn next_batch(&self, n: usize) -> Vec<Event> {
        self.waiting.iter().take(n).map(|(e, _)| e.clone()).collect()
    }

    /// Removes the events a receipt confirmed, found by ID: a full queue may have dropped some while they were on the way.
    pub fn confirm(&mut self, sent: &[Event]) -> std::io::Result<()> {
        let ids: HashSet<_> = sent.iter().map(|e| e.event_id).collect();
        let before = self.waiting.len();
        self.waiting.retain(|(e, _)| !ids.contains(&e.event_id));
        if self.waiting.len() < before { self.rewrite()?; }
        Ok(())
    }

    // A new file replaces the old one in one step, so a crash leaves one of the two, never half.
    // shortcut: rewrites the whole file, use segments when queues are larger than a few MB
    fn rewrite(&mut self) -> std::io::Result<()> {
        let mut raw = Vec::new();
        for (event, _) in &self.waiting { raw.extend(record(event)?); }
        let next = self.path.with_extension("next");
        let mut file = File::create(&next)?;
        file.write_all(&raw)?;
        file.sync_all()?;
        std::fs::rename(&next, &self.path)?;
        self.file = OpenOptions::new().append(true).open(&self.path)?;
        Ok(())
    }
}

fn record(event: &Event) -> std::io::Result<Vec<u8>> {
    let body = serde_json::to_vec(event)?;
    let mut record = Vec::with_capacity(body.len() + 8);
    record.extend((body.len() as u32).to_le_bytes());
    record.extend(crc32fast::hash(&body).to_le_bytes());
    record.extend(&body);
    Ok(record)
}
