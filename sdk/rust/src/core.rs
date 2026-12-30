//! Everything the library decides, without threads: what is kept, what is sent next, and what an answer changes.
use crate::answer::{self, Do, Pace};
use crate::controls::{Asking, Controls, good_details};
use crate::login::Following;
use crate::people::Chosen;
use crate::queue::Queue;
use crate::state::{self, Disk, Dropped, Said, State};
use crate::world::{self, Answer, At, Request, World};
use crate::{Config, DROPPED, Props, Status, props};
use dwell_contract::{Batch, Event, Feedback, Identify};
use std::collections::HashSet;
use std::sync::{Arc, Mutex, atomic::{AtomicUsize, Ordering::SeqCst}, mpsc::Sender};
use std::time::{Duration, Instant};
use uuid::Uuid;

const MINUTE: i64 = 60_000;
const SESSION: i64 = 30 * MINUTE;
const ACTIVE_EVERY: i64 = 4 * MINUTE;
/// Who comes back so soon was not away: the focus went from one window of the app to another.
const SWITCH: i64 = 1000;
/// Who comes back so soon did not open the app again.
const SAME_LOOK: i64 = 10_000;
const SEND_AFTER: i64 = 30_000;
const SEND_COUNT: usize = 20;
const BATCH_EVENTS: usize = 500;
const BATCH_BYTES: u64 = 900_000;
/// Events in the same millisecond get times of their own, but in a burst no further ahead of the clock than this.
const AHEAD: i64 = 100;
/// Events whose clocks agree this well can share one `sent_at`.
const SAME_CLOCK: i64 = 1000;

const OPENED: &str = "app_opened";
const ACTIVE: &str = "app_active";
const CLOSED: &str = "app_closed";

pub struct Core {
    pub config: Config,
    pub world: Arc<dyn World>,
    pub shared: Arc<Shared>,
    pub state: State,
    /// Whether `state` changed since it was saved.
    pub dirty: bool,
    pub disk: Disk,
    pub queue: Queue,
    /// Where to send, or why not.
    pub url: Result<String, String>,
    pub in_use: bool,
    /// The app left the front a moment ago, and may come back at once.
    leaving: Option<At>,
    /// When it left the front, on the clock that only counts forward.
    left: Option<i64>,
    /// The app left the front, and the library adds nothing until it returns.
    away: bool,
    /// `app_opened` was recorded for the present use.
    opened: bool,
    /// The time of the last event of this process.
    last: Option<At>,
    /// Sending goes on until nothing waits.
    go: bool,
    /// Events in one batch. Smaller after the server said "too large".
    limit: usize,
    pub busy: Option<Busy>,
    pub pace: Pace,
    pub asking: Asking,
    pub login: Following,
    pub problem: Option<String>,
    /// Stays until there is a new token, also when sending events works.
    pub sign_in_problem: Option<String>,
    /// The app ends: the last moment to send, and who waits for it.
    pub closing: Option<(Instant, Sender<()>)>,
}

/// What the app can read at any time without waiting.
pub struct Shared {
    pub status: Mutex<Status>,
    pub controls: Controls,
    pub jobs: Sender<Job>,
    /// Answers of this app that are in the file, while their jobs still wait.
    pub answers: AtomicUsize,
}

/// One call of the app, done by the thread that owns everything.
pub type Job = Box<dyn FnOnce(&mut Core) + Send>;

/// The one request that is on its way.
pub enum Busy { Controls, Consent(Chosen), Link(Uuid, String), Feedback(Uuid), Batch(Sent) }

pub struct Sent {
    batch: Uuid,
    ids: HashSet<Uuid>,
    /// Events that a full queue dropped since. The oldest go first, and those are the ones that were sent.
    overtaken: u64,
}

pub enum Next {
    Send(Request),
    /// Nothing before this time on the forward clock.
    Wait(Option<i64>),
}

impl Core {
    /// Reads only the small state file. The events are read by `load`, away from the app's thread.
    pub fn new(mut config: Config, world: Arc<dyn World>, jobs: Sender<Job>) -> Self {
        let (disk, state) = Disk::open(&config.folder);
        config.controls.details = good_details(config.controls.details);
        let shared = Arc::new(Shared { status: Mutex::default(), controls: Controls::new(&config.controls, &state.controls, jobs.clone()), jobs, answers: AtomicUsize::new(0) });
        let core = Self {
            url: world::address(&config.url), queue: Queue::in_memory(config.max_bytes), dirty: true,
            in_use: false, leaving: None, left: None, away: false, opened: false, last: None, go: false, limit: BATCH_EVENTS, busy: None, pace: Pace::default(), asking: Asking::new(), login: Following::new(config.login.clone()), problem: None, sign_in_problem: None, closing: None,
            config, world, shared, state, disk,
        };
        core.show();
        core
    }

    pub fn load(&mut self) {
        let Some(path) = self.disk.events() else { return };
        match Queue::open(&path, self.config.max_bytes) {
            Ok(queue) => self.queue = queue,
            Err(e) => self.queue.problem = Some(format!("events wait in memory only: {e}")),
        }
        if let Some(lost) = self.queue.damaged {
            self.state.dropped.invalid += lost;
            // The count first. A crash in between counts twice, but loses nothing silently.
            self.save();
            self.queue.repair();
        }
        // A no that this file does not know: the app was killed in between, or another process heard it.
        if self.state.said == Some(true) && !self.state.analytics && self.disk.events().is_some() { self.choose(self.world.at(), false) }
        // The app was killed before a no from elsewhere had deleted everything.
        if self.state.elsewhere { self.queue.clear() }
        // The state is not saved with each event, so the last event knows better.
        if let Some(w) = self.queue.iter().next_back().filter(|w| w.event.visitor == self.state.visitor) {
            self.state.session = Some(w.event.session);
            self.state.last_use = w.event.ts;
        }
    }

    /// `saved` is what `save_answer` gave, in the thread of the app.
    pub fn consent(&mut self, at: At, yes: bool, saved: std::io::Result<Said>) {
        self.shared.answers.fetch_sub(1, SeqCst);
        if !yes { self.disk.sync_refusal() }
        match saved {
            Ok(said) => self.follow(at, said, said.yes),
            // It counts in memory, but a no on the disk wins.
            Err(_) => if !yes || state::answer(&self.disk.refusal).is_none_or(|said| said.yes) { self.answer_consent(at, yes) }
        }
        self.disk.answer_problem = saved.err().map(|e| format!("the answer about consent could not be saved: {e}"));
        // A no on the disk was stronger.
        if self.state.analytics != yes { return }
        let elsewhere = yes && std::mem::take(&mut self.state.elsewhere);
        if elsewhere || self.state.said != Some(yes) { self.choose(at, yes) }
        if yes { self.login.wanted = true; self.resume(at) }
    }

    /// What waited before a no goes, also when there was a yes since.
    fn follow(&mut self, at: At, said: Said, turn_on: bool) {
        // A yes without an earlier no has no ID, also when somebody deleted the file.
        let new = !said.no.is_nil() && said.no != self.state.no;
        if new || !said.yes { self.answer_consent(at, false) }
        // Only now, so that a crash in between deletes again.
        if new { self.state.no = said.no; self.save() }
        if turn_on { self.answer_consent(at, true) }
    }

    fn answer_consent(&mut self, at: At, yes: bool) {
        if yes == self.state.analytics && (yes || self.queue.len() + self.state.links.len() == 0) { return }
        self.state.analytics = yes;
        self.dirty = true;
        if yes { self.login.wanted = true; self.resume(at) } else { self.state.elsewhere = false; self.forget() }
    }

    /// Everything that waits goes, except feedback and the choice itself.
    pub fn forget(&mut self) {
        self.state.links.clear();
        self.state.session = None;
        self.save();
        self.opened = false;
        self.queue.clear();
        if let Some(Busy::Batch(sent)) = &mut self.busy { sent.ids.clear() }
    }

    /// Recording begins again while the app is in use.
    pub fn resume(&mut self, at: At) { if self.in_use && !self.opened { self.record(at, Uuid::now_v7(), OPENED, Props::new()) } }

    /// Without `props` the event was not valid.
    pub fn track(&mut self, at: At, id: Uuid, name: &str, props: Option<Props>) {
        if !self.allowed() { return }
        // The timer may be late, for example after the laptop slept.
        self.leave_when_due(at.forward);
        match props {
            Some(props) => self.record(at, id, name, props),
            None => { self.state.dropped.invalid += 1; self.dirty = true }
        }
    }

    pub fn use_changed(&mut self, at: At, in_use: bool) {
        if in_use {
            if self.leaving.take_if(|l| at.forward - l.forward < SWITCH).is_some() { return }
            self.leave();
            if self.in_use { return }
            (self.in_use, self.away) = (true, false);
            if self.left.is_some_and(|l| at.forward - l < SAME_LOOK) && self.session_runs(at) { self.opened = true }
            // An event just after the start has opened the app already.
            if !self.opened { self.record(at, Uuid::now_v7(), OPENED, Props::new()) }
            self.pace.hurry();
            self.asking.pace.hurry();
            self.login.wanted = true;
        } else if self.in_use && self.leaving.is_none() { self.leaving = Some(at) }
    }

    pub fn leave_when_due(&mut self, now: i64) { if self.leaving.is_some_and(|l| now - l.forward >= SWITCH) { self.leave() } }

    /// The app is really out of the front, since the moment it was left.
    fn leave(&mut self) {
        let Some(at) = self.leaving.take() else { return };
        (self.in_use, self.away) = (false, true);
        self.record(at, Uuid::now_v7(), CLOSED, Props::new());
        self.opened = false;
        self.left = Some(at.forward);
        self.go = true;
    }

    /// Needs no consent: the person sends it on purpose, and it has no visitor.
    pub fn feedback(&mut self, mut f: Feedback) {
        let c = &self.config;
        (f.system, f.system_version, f.language) = (c.system.clone(), c.system_version.clone(), c.language.clone());
        self.state.feedback.push(f);
        self.dirty = true;
    }

    /// Sends now, unless the server asked to wait.
    pub fn flush(&mut self) {
        self.go = true;
        self.pace.hurry();
    }

    pub fn close(&mut self, at: At, until: Instant, done: Sender<()>) {
        self.use_changed(at, false);
        self.leave();
        self.asking.missing = false;
        self.flush();
        self.closing = Some((until, done));
    }

    fn session_runs(&self, at: At) -> bool {
        let idle = match self.last { Some(last) => at.forward - last.forward, None => (at.ts - self.state.last_use).abs() };
        self.state.session.is_some() && idle < SESSION
    }

    fn record(&mut self, at: At, id: Uuid, name: &str, props: Props) {
        if !self.allowed() { return }
        if !self.session_runs(at) {
            // The end of a session that is long over is not a new visit.
            if name == CLOSED { return }
            self.state.session = Some(Uuid::new_v4());
            self.dirty = true;
            if name == OPENED || name == ACTIVE { return self.push(at, id, OPENED, Props::new()) }
            // Before the event that caused it. Reports about steps see no order in equal times.
            self.push(at.later(-1), id, OPENED, Props::new());
            // IDs sort by time too, so the opening has the older one.
            return self.push(at, Uuid::now_v7(), name, props);
        }
        self.push(at, id, name, props);
    }

    fn push(&mut self, mut at: At, event_id: Uuid, name: &str, props: Props) {
        let Some(session) = self.state.session else { return };
        if let Some(last) = self.last {
            let jumped = ((at.ts - last.ts) - (at.forward - last.forward)).abs() > SAME_CLOCK;
            if !jumped && at.ts <= last.ts { at = at.later((last.ts + 1 - at.ts).min(AHEAD)) }
        }
        self.queue.push(Event { event_id, ts: at.ts, visitor: self.state.visitor, session, name: name.into(), version: self.config.version.clone(), props }, at.forward);
        self.state.last_use = at.ts;
        self.last = Some(at);
        if name == OPENED { self.opened = !self.away }
        let full = std::mem::take(&mut self.queue.dropped);
        if full > 0 {
            self.state.dropped.full += full;
            self.dirty = true;
            if let Some(Busy::Batch(sent)) = &mut self.busy { sent.overtaken += full }
        }
    }

    /// What to do now. Also records the sign of life.
    pub fn next(&mut self) -> Next {
        let at = self.world.at();
        // Somebody may have answered in another process.
        if let Some(said) = state::answer(&self.disk.refusal) {
            // A yes of this app has its place between the events, and its job comes there.
            let turn_on = said.yes && self.shared.answers.load(SeqCst) == 0;
            let before = self.state.analytics;
            self.follow(at, said, turn_on);
            // Somebody answered in another process, which may end before it can send that.
            let after = self.state.analytics;
            if after != before && self.shared.answers.load(SeqCst) == 0 && self.state.said != Some(after) && self.disk.events().is_some() { self.choose(at, after) }
        }
        let now = at.forward;
        self.leave_when_due(now);
        let mut wake: Option<i64> = self.leaving.map(|l| l.forward + SWITCH);
        if self.in_use && self.allowed() && let Some(last) = self.last {
            if now >= last.forward + ACTIVE_EVERY { self.record(at, Uuid::now_v7(), ACTIVE, Props::new()) }
            let active = self.last.map_or(now, |l| l.forward) + ACTIVE_EVERY;
            wake = Some(wake.map_or(active, |w| w.min(active)));
        }
        if let Some(due) = self.ask_login(now) { wake = Some(wake.map_or(due, |w| w.min(due))) }
        if self.busy.is_some() || self.url.is_err() { return Next::Wait(wake) }
        if let Some(due) = self.ask_at(now) {
            if due <= now { return self.ask() }
            wake = Some(wake.map_or(due, |w| w.min(due)));
        }
        let wake_at = |t: i64| Next::Wait(Some(wake.map_or(t, |w| w.min(t))));
        if let Some(until) = self.pace.until(now) { return wake_at(until) }
        // First, and also after a no, when only this and feedback may be sent.
        if let Some(c) = self.state.choice.clone() { return self.send_choice(at, c) }
        if let Some(l) = self.state.links.iter().find(|l| !l.stale) {
            let next = self.request("/v1/identify", &Identify { install: self.state.install, visitor: l.visitor, platform: self.config.platform, token: l.token.clone() });
            self.busy = Some(Busy::Link(l.visitor, l.token.clone()));
            return next;
        }
        if let Some(f) = self.state.feedback.first() {
            let next = self.request("/v1/feedback", f);
            self.busy = Some(Busy::Feedback(f.id));
            return next;
        }
        let Some(first) = self.queue.iter().next().filter(|_| self.allowed()) else { self.go = false; return Next::Wait(wake) };
        let due = first.forward.map_or(now, |f| f + SEND_AFTER);
        if !self.go && self.queue.len() < SEND_COUNT && now < due { return wake_at(due) }
        self.go = true;
        let batch = self.batch(at);
        self.busy = Some(Busy::Batch(Sent { batch: batch.batch, ids: batch.events.iter().map(|e| e.event_id).collect(), overtaken: 0 }));
        self.request("/v1/batch", &batch)
    }

    pub fn request(&self, path: &str, body: &impl serde::Serialize) -> Next {
        let url = format!("{}{path}", self.url.as_deref().unwrap_or_default());
        Next::Send(Request { url, key: self.config.app_key.clone(), body: serde_json::to_vec(body).unwrap_or_default(), etag: None, timeout: Duration::from_secs(30) })
    }

    /// The oldest events that can share one `sent_at`.
    fn batch(&self, at: At) -> Batch {
        let (mut n, mut bytes, mut sent_at) = (0, 0, at.ts);
        for w in self.queue.iter().take(self.limit) {
            // The present time on the clock the event was recorded with, also when that clock was changed since.
            let present = w.forward.map_or(at.ts, |f| w.event.ts + at.forward - f);
            if n == 0 { sent_at = present }
            bytes += w.bytes;
            if n > 0 && (bytes > BATCH_BYTES || (present - sent_at).abs() > SAME_CLOCK) { break }
            n += 1;
        }
        Batch { batch: Uuid::now_v7(), sent_at, install: self.state.install, platform: self.config.platform, events: self.queue.next_batch(n) }
    }

    pub fn answered(&mut self, a: Answer) {
        let at = self.world.at();
        match self.busy.take() {
            None => {}
            Some(Busy::Controls) => self.controls_answered(at, a),
            Some(Busy::Consent(sent)) => self.choice_answered(at, &a, &sent),
            Some(Busy::Link(visitor, token)) => self.link_answered(at, &a, visitor, &token),
            Some(Busy::Feedback(id)) => match answer::feedback(&a, id) {
                Do::Done(()) => { self.state.feedback.retain(|f| f.id != id); self.arrived(at) }
                Do::Drop => {
                    self.state.feedback.retain(|f| f.id != id);
                    self.dirty = true;
                    self.problem = Some("feedback was refused and will not be sent again".into());
                }
                other => self.hold(at, &other, &a),
            },
            Some(Busy::Batch(Sent { batch, ids, overtaken })) => match answer::batch(&a, batch) {
                Do::Done(receipt) => {
                    let me = self.state.visitor;
                    let (deleted, no) = (receipt.deleted_visitors.contains(&me), receipt.refused_visitors.contains(&me));
                    let refused: HashSet<Uuid> = receipt.refused.into_iter().filter(|id| ids.contains(id)).collect();
                    let (mut here, mut here_refused, mut reports) = (0, 0, 0);
                    for w in self.queue.iter().take_while(|w| ids.contains(&w.event.event_id)) {
                        here += 1;
                        if refused.contains(&w.event.event_id) { here_refused += 1; reports += u64::from(w.event.name == DROPPED) }
                    }
                    self.state.dropped.refused += here_refused - reports;
                    // What a full queue dropped while it was on its way has arrived after all, unless it was refused.
                    let arrived = (ids.len() as u64 - here).min(overtaken).saturating_sub(refused.len() as u64 - here_refused);
                    self.state.dropped.full = self.state.dropped.full.saturating_sub(arrived);
                    self.arrived(at);
                    // Before the events go, because they knew when the app was last used.
                    self.save();
                    self.queue.confirm(&ids);
                    self.limit = (self.limit * 2).min(BATCH_EVENTS);
                    // A choice that still waits is newer than this, and its own answer decides.
                    if deleted { self.visitor_deleted() } else if no && self.state.choice.is_none() { self.refuse_elsewhere() }
                    self.report_dropped(at);
                }
                Do::Split if ids.len() > 1 => self.limit = ids.len() / 2,
                other => self.hold(at, &other, &a),
            },
        }
    }

    pub fn arrived(&mut self, at: At) {
        self.state.last_sent = Some(at.ts);
        self.dirty = true;
        self.pace.ok();
        self.problem = None;
    }

    pub fn hold<T>(&mut self, at: At, todo: &Do<T>, a: &Answer) {
        self.pace.hold(todo, at.forward, self.world.random());
        self.problem = Some(why(a));
    }

    fn report_dropped(&mut self, at: At) {
        // Not a reason to start a visit, or to make one longer after the app was left.
        if self.state.dropped == Dropped::default() || self.away || !self.session_runs(at) { return }
        let Dropped { full, refused, invalid } = std::mem::take(&mut self.state.dropped);
        self.dirty = true;
        self.record(at, Uuid::now_v7(), DROPPED, props! { "full" => full, "refused" => refused, "invalid" => invalid });
    }

    pub fn save(&mut self) {
        self.dirty = false;
        self.disk.save(&self.state);
    }

    /// Saves what changed and shows it to the app.
    pub fn settle(&mut self) {
        if self.dirty { self.save() }
        self.show();
    }

    fn show(&self) {
        let long = (!crate::check::version(&self.config.version)).then(|| "every event is refused: the version is longer than 50 characters".into());
        let problem = self.disk.answer_problem.clone().or(self.disk.problem.clone()).or(self.queue.problem.clone()).or(self.url.clone().err()).or(long).or(self.problem.clone()).or(self.sign_in_problem.clone()).or(self.login.ignored.then(|| "identify and reset do nothing, because the library follows the login of the app".into()));
        let status = Status { consent: self.allowed(), refused_elsewhere: self.state.elsewhere, needs_token: self.needs_token(), waiting: self.queue.len(), messages: usize::from(self.state.choice.is_some()) + self.state.links.len() + self.state.feedback.len(), dropped: self.state.dropped, last_sent: self.state.last_sent, problem, saved: self.queue.problem.is_none() && self.disk.problem.is_none() && self.disk.answer_problem.is_none() };
        *crate::lock(&self.shared.status) = status;
    }
}

pub fn why(a: &Answer) -> String {
    match a.status {
        0 => format!("no answer: {}", a.problem),
        401 | 403 => "the app key is wrong or switched off".into(),
        200 => "the answer is not from Dwell, perhaps from a login page".into(),
        status => format!("the server answered {status}"),
    }
}
