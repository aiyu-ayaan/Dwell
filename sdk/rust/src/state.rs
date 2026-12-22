//! What is remembered between two starts, except the events: one small file, replaced in one step.
use crate::controls::Saved;
use crate::people::Link;
use dwell_contract::Feedback;
use serde::{Deserialize, Serialize};
use std::fs::{File, TryLockError};
use std::io::Write;
use std::path::{Path, PathBuf};
use uuid::Uuid;

#[derive(Serialize, Deserialize, Debug)]
#[serde(default)]
pub struct State {
    pub install: Uuid,
    pub visitor: Uuid,
    /// None: the next event starts one.
    pub session: Option<Uuid>,
    /// The device clock at the last event.
    pub last_use: i64,
    pub analytics: bool,
    /// The company's ID of the person the server linked this visitor to.
    pub person: Option<String>,
    pub links: Vec<Link>,
    pub feedback: Vec<Feedback>,
    pub dropped: Dropped,
    pub last_sent: Option<i64>,
    pub controls: Saved,
}

impl Default for State {
    fn default() -> Self {
        Self { install: Uuid::new_v4(), visitor: Uuid::new_v4(), session: None, last_use: 0, analytics: false, person: None, links: Vec::new(), feedback: Vec::new(), dropped: Dropped::default(), last_sent: None, controls: Saved::default() }
    }
}

/// Events that were lost, by reason, since the last report about it.
#[derive(Serialize, Deserialize, Clone, Copy, Default, PartialEq, Eq, Debug)]
#[serde(default)]
pub struct Dropped {
    /// The oldest ones, because no more could wait.
    pub full: u64,
    /// The server says they will never be valid.
    pub refused: u64,
    /// `track` was called with something the server would refuse, or the file on the device was damaged.
    pub invalid: u64,
}

pub struct Disk {
    /// This file is the no, for every process that uses the folder.
    refusal: PathBuf,
    /// None: another process owns the folder, or it cannot be used.
    folder: Option<PathBuf>,
    /// Held as long as this process owns the folder.
    _lock: Option<File>,
    pub problem: Option<String>,
    /// Why the last answer about consent is not on the disk.
    pub answer_problem: Option<String>,
}

pub fn refusal(folder: &Path) -> PathBuf { folder.join("dwell").join("refused") }

/// Saves the answer about consent. Works beside the thread that has the queue, so no slow disk and no other process holds up a no. Gives whether there was a no before.
pub fn save_answer(refusal: &Path, yes: bool) -> std::io::Result<bool> {
    let before = refusal.exists();
    if !yes && !before {
        std::fs::create_dir_all(refusal.parent().unwrap_or(refusal))?;
        File::create(refusal)?;
    }
    // Another process may have been faster.
    if yes && before && let Err(e) = std::fs::remove_file(refusal) && refusal.exists() { return Err(e) }
    Ok(before)
}

impl Disk {
    pub fn open(folder: &Path) -> (Self, State) {
        let refusal = refusal(folder);
        // A folder of its own, because the app keeps its files next to it.
        let folder = folder.join("dwell");
        let lock = std::fs::create_dir_all(&folder).and_then(|()| File::create(folder.join("lock"))).map_err(TryLockError::Error).and_then(|f| f.try_lock().map(|()| f));
        // A broken file gives new IDs. The events have a file of their own and stay.
        let mut state: State = std::fs::read(folder.join("state.json")).ok().and_then(|raw| serde_json::from_slice(&raw).ok()).unwrap_or_default();
        state.analytics &= !refusal.exists();
        let problem = match lock {
            Ok(lock) => return (Self { refusal, folder: Some(folder), _lock: Some(lock), problem: None, answer_problem: None }, state),
            Err(TryLockError::WouldBlock) => "another process uses the folder, so everything is in memory only".into(),
            Err(TryLockError::Error(e)) => format!("the folder cannot be used, so everything is in memory only: {e}"),
        };
        // What waits there is sent by its owner.
        let state = State { dropped: Dropped::default(), links: Vec::new(), feedback: Vec::new(), ..state };
        (Self { refusal, folder: None, _lock: None, problem: Some(problem), answer_problem: None }, state)
    }

    pub fn events(&self) -> Option<PathBuf> { self.folder.as_ref().map(|f| f.join("events")) }

    pub fn is_refused(&self) -> bool { self.refusal.exists() }

    /// The no is there for every process already. After this it survives a power cut too.
    pub fn sync_refusal(&self) { let _ = File::options().write(true).open(&self.refusal).and_then(|f| f.sync_all()); }

    pub fn save(&mut self, state: &State) {
        let Some(folder) = &self.folder else { return };
        let write = || {
            let next = folder.join("state.next");
            let mut file = File::create(&next)?;
            file.write_all(&serde_json::to_vec(state)?)?;
            file.sync_all()?;
            std::fs::rename(&next, folder.join("state.json"))
        };
        self.problem = write().err().map(|e| format!("the state is in memory only: {e}"));
    }
}
