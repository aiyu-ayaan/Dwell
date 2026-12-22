//! The one thread that owns the disk and decides what is sent.
use crate::core::{Busy, Core, Job, Next};
use crate::state;
use crate::world::{Answer, Request};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

/// The timer stands still while a laptop sleeps, so what is due is looked up at least this often.
const LOOK: Duration = Duration::from_secs(60);

pub fn run(mut core: Core, work: Receiver<Job>) {
    core.load();
    while core.closing.as_ref().is_none_or(|(until, _)| Instant::now() < *until) {
        let next = core.next();
        core.settle();
        let at = match next {
            Next::Send(request) => { send(&mut core, request); continue }
            // Nothing more to send now, or it has to wait.
            Next::Wait(_) if core.closing.is_some() && core.busy.is_none() => break,
            Next::Wait(at) => at,
        };
        let now = core.world.at().forward;
        let due = at.map(|t| Duration::from_millis((t - now).max(0) as u64).min(LOOK));
        let end = core.closing.as_ref().map(|(until, _)| until.saturating_duration_since(Instant::now()));
        let job = match due.into_iter().chain(end).min() {
            Some(wait) => work.recv_timeout(wait),
            None => work.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        // In groups, so that many calls at once are saved and shown once.
        for job in job.into_iter().chain(work.try_iter().take(1000)) { job(&mut core) }
    }
    core.settle();
    let closing = core.closing.take();
    drop(core); // frees the folder before the app hears that this is done
    drop(closing);
}

/// The request gets a short thread of its own. A server that hangs must not keep new events from the disk.
pub fn send(core: &mut Core, request: Request) {
    let (world, jobs) = (core.world.clone(), core.shared.jobs.clone());
    let (refusal, no, asked) = (core.disk.refusal.clone(), core.state.no, matches!(core.busy, Some(Busy::Link(..) | Busy::Batch(_))));
    let started = std::thread::Builder::new().name("dwell-send".into()).spawn(move || {
        // The last look: a no since then means that this never leaves. The next turn deletes it.
        if asked && state::answer(&refusal).is_some_and(|said| !said.yes || said.no != no) {
            let _ = jobs.send(Box::new(|core| core.busy = None));
            return;
        }
        let a = catch_unwind(AssertUnwindSafe(|| world.send(&request))).unwrap_or_else(|_| Answer { problem: "the request failed".into(), ..Default::default() });
        let _ = jobs.send(Box::new(move |core| core.answered(a)));
    });
    if let Err(e) = started { core.answered(Answer { problem: e.to_string(), ..Default::default() }) }
}
