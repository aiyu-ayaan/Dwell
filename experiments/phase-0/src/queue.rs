//! The events waiting on a device. They survive a crash at any moment.
use crate::event::Event;
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;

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
