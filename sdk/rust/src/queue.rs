//! The events waiting on a device. They survive a crash at any moment.
use dwell_contract::Event;
use std::collections::{HashSet, VecDeque};
use std::fs::{File, OpenOptions};
use std::io::{Error, Read, Result, Write};
use std::path::{Path, PathBuf};

/// Dead records may take this much before the file is written again without them.
const DEAD_BYTES: u64 = 1 << 20;
/// Longer than any event the library saves.
const LONGEST: usize = 1 << 16;

/// Append-only file: [length u32][crc32 u32][JSON], repeated. The JSON is an event, or the ID of an event: it and all before it were sent.
// shortcut: all waiting events are also in memory, read them from the file when 50 MB of memory is too much
pub struct Queue {
    path: Option<PathBuf>,
    /// None: the storage failed, or belongs to another process. Everything goes on in memory.
    file: Option<File>,
    file_bytes: u64,
    max_bytes: u64,
    waiting: VecDeque<Waiting>,
    live_bytes: u64,
    /// Events lost because the queue was full.
    pub dropped: u64,
    /// The file has damaged records, and so many events are lost.
    pub damaged: Option<u64>,
    /// Why the storage failed.
    pub problem: Option<String>,
}

pub struct Waiting {
    pub event: Event,
    pub bytes: u64,
    /// The clock that only counts forward, when it was recorded. None for events of an earlier process, whose clock was another.
    pub forward: Option<i64>,
}

impl Queue {
    pub fn in_memory(max_bytes: u64) -> Self {
        Self { path: None, file: None, file_bytes: 0, max_bytes, waiting: VecDeque::new(), live_bytes: 0, dropped: 0, damaged: None, problem: None }
    }

    pub fn open(path: &Path, max_bytes: u64) -> Result<Self> {
        let mut file = OpenOptions::new().read(true).append(true).create(true).open(path)?;
        let mut raw = Vec::new();
        file.read_to_end(&mut raw)?;
        let mut queue = Self { path: Some(path.into()), ..Self::in_memory(max_bytes) };
        // None: a damaged event. It keeps its place, because a later record can say that everything up to some event was sent.
        let mut found: VecDeque<Option<Waiting>> = VecDeque::new();
        let (mut at, mut lost, mut damaged) = (0, 0, false);
        while at < raw.len() {
            if let Some(body) = valid(&raw, at) {
                at += 8 + body.len();
                if let Ok(sent) = serde_json::from_slice::<uuid::Uuid>(body) {
                    // Not there: it was damaged. Then the ones before it are sent again, and repeats count once.
                    if let Some(i) = found.iter().position(|w| w.as_ref().is_some_and(|w| w.event.event_id == sent)) { found.drain(..=i); }
                    continue;
                }
                let event = serde_json::from_slice(body).ok();
                damaged |= event.is_none();
                found.push_back(event.map(|event| Waiting { event, bytes: 8 + body.len() as u64, forward: None }));
                continue;
            }
            let next = (at + 1..raw.len()).find(|i| valid(&raw, *i).is_some());
            // A record cut short by a crash. It was never there.
            if next.is_none() && half_written(&raw[at..]) { break }
            let end = next.unwrap_or(raw.len());
            let events = events_in(&raw[at..end]);
            found.extend((0..events).map(|_| None));
            // Only a record about sent events was damaged. They come back, and repeats count once.
            if events == 0 { lost += 1 }
            (at, damaged) = (end, true);
        }
        for w in found { match w { Some(w) => queue.add(w), None => lost += 1 } }
        if damaged { queue.damaged = Some(lost) }
        // New records must not follow garbage.
        else { file.set_len(at as u64)? }
        queue.file = Some(file);
        queue.file_bytes = at as u64;
        Ok(queue)
    }

    /// Writes the file again without what was damaged. Called after the count is saved.
    pub fn repair(&mut self) {
        self.damaged = None;
        self.rewrite();
    }

    pub fn len(&self) -> usize { self.waiting.len() }
    pub fn iter(&self) -> impl DoubleEndedIterator<Item = &Waiting> { self.waiting.iter() }
    pub fn on_disk(&self) -> bool { self.file.is_some() }

    /// Never fails: when the disk does, the event waits in memory.
    pub fn push(&mut self, event: Event, forward: i64) {
        let record = record(&event);
        let bytes = record.len() as u64;
        self.add(Waiting { event, bytes, forward: Some(forward) });
        self.append(&record);
        if self.live_bytes > self.max_bytes {
            // A little more goes than needed, so that a full queue is not written again for each event.
            while self.live_bytes > self.max_bytes - self.max_bytes / 32 {
                // A lost report about lost events is not itself a lost event.
                if self.waiting[0].event.name != crate::DROPPED { self.dropped += 1 }
                self.forget(1);
            }
            self.rewrite();
        } else if self.file_bytes > self.max_bytes { self.rewrite() }
    }

    pub fn next_batch(&self, n: usize) -> Vec<Event> { self.iter().take(n).map(|w| w.event.clone()).collect() }

    /// Removes the events a receipt confirmed, found by ID: a full queue may have dropped some while they were on the way.
    pub fn confirm(&mut self, sent: &HashSet<uuid::Uuid>) {
        // Batches are taken from the front and nothing is added there, so what is left of them is there too.
        let gone = self.iter().take_while(|w| sent.contains(&w.event.event_id)).count();
        let last = gone.checked_sub(1).map(|i| self.waiting[i].event.event_id);
        self.forget(gone);
        let dead = self.file_bytes.saturating_sub(self.live_bytes);
        if self.waiting.is_empty() || !self.on_disk() || dead > DEAD_BYTES.max(self.live_bytes) { self.rewrite() }
        else if let Some(last) = last { self.append(&frame(format!("\"{last}\"").as_bytes())) }
    }

    pub fn clear(&mut self) {
        self.waiting.clear();
        self.live_bytes = 0;
        // Even when nothing can be written, what somebody took back should not stay.
        if let Some(path) = &self.path { let _ = std::fs::remove_file(path); }
        self.rewrite();
    }

    fn add(&mut self, w: Waiting) { self.live_bytes += w.bytes; self.waiting.push_back(w) }
    fn forget(&mut self, n: usize) { for w in self.waiting.drain(..n.min(self.waiting.len())) { self.live_bytes -= w.bytes } }

    fn append(&mut self, record: &[u8]) {
        let Some(file) = &mut self.file else { return };
        match file.write_all(record) {
            Ok(()) => self.file_bytes += record.len() as u64,
            Err(e) => self.fail(e),
        }
    }

    fn fail(&mut self, e: Error) {
        self.file = None;
        self.problem = Some(format!("events wait in memory only: {e}"));
    }

    // A new file replaces the old one in one step, so a crash leaves one of the two, never half.
    fn rewrite(&mut self) {
        let Some(path) = &self.path else { return };
        let write = || {
            let next = path.with_extension("next");
            let mut file = std::io::BufWriter::new(File::create(&next)?);
            for w in &self.waiting { file.write_all(&record(&w.event))? }
            file.into_inner()?.sync_all()?;
            std::fs::rename(&next, path)?;
            OpenOptions::new().append(true).open(path)
        };
        match write() {
            Ok(file) => { self.file = Some(file); self.file_bytes = self.live_bytes; self.problem = None }
            Err(e) => self.fail(e),
        }
    }
}

fn record(event: &Event) -> Vec<u8> { frame(&serde_json::to_vec(event).unwrap_or_default()) }

fn length(raw: &[u8]) -> usize { u32::from_le_bytes(raw[..4].try_into().unwrap()) as usize }
fn checksum(raw: &[u8]) -> u32 { u32::from_le_bytes(raw[4..8].try_into().unwrap()) }

/// The JSON of the record that starts here, if one does.
fn valid(raw: &[u8], at: usize) -> Option<&[u8]> {
    let head = raw.get(at..at + 8)?;
    // Zeros, as a power cut leaves them, would be a valid record of no length.
    let body = raw.get(at + 8..at + 8 + Some(length(head)).filter(|n| (1..=LONGEST).contains(n))?)?;
    (crc32fast::hash(body) == checksum(head)).then_some(body)
}

/// Whether the end of the file is the start of a record. If its text is complete, only its length is damaged.
fn half_written(end: &[u8]) -> bool {
    end.len() < 8 || (end.len() - 8 < length(end) && length(end) <= LONGEST && crc32fast::hash(&end[8..]) != checksum(end))
}

/// How many events a damaged stretch had. A record whose first letters are damaged is known by its length: three IDs alone are longer.
fn events_in(raw: &[u8]) -> usize {
    const START: &[u8] = b"{\"event_id\"";
    let first_is_damaged = raw.len() >= 150 && !raw[8..].starts_with(START);
    raw.windows(START.len()).filter(|w| *w == START).count() + usize::from(first_is_damaged)
}

fn frame(body: &[u8]) -> Vec<u8> {
    let mut record = Vec::with_capacity(body.len() + 8);
    record.extend((body.len() as u32).to_le_bytes());
    record.extend(crc32fast::hash(body).to_le_bytes());
    record.extend(body);
    record
}
