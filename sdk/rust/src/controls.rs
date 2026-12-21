//! Values that the team sets in the admin app. The app reads them from memory and never waits for the server.
use crate::answer::{self, Do, Pace};
use crate::core::{Busy, Core, Job, Next, why};
use crate::world::{Answer, At};
use crate::{Props, Value, check, lock};
use dwell_contract::ConfigRequest;
use serde::{Deserialize, Serialize};
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// How soon after a question the next one may follow.
const PAUSE: i64 = 10_000;

/// A value with more lists and groups inside each other counts as missing.
const LEVELS: usize = 100;

/// When new values start to count.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub enum Apply {
    /// At the next start, or when the app calls `apply()`. A screen does not change while somebody uses it.
    #[default]
    NextStart,
    /// As soon as they arrive.
    AtOnce,
}

/// Every setting has a value that fits most apps: `ControlSettings { refresh_seconds: 300, ..Default::default() }`.
#[derive(Clone, Debug)]
pub struct ControlSettings {
    /// The values built into the app, in one place. A default given in a read comes first.
    pub defaults: Props,
    /// How often to ask while the app is in use. At least 60, or 10 with `debug`.
    pub refresh_seconds: u64,
    /// For one request, 1 to 30.
    pub timeout_seconds: u64,
    pub apply: Apply,
    /// What the app knows about itself, for lines of controls: up to 100 texts, numbers, true or false. Dwell does not store them.
    pub details: Props,
    pub debug: bool,
}

impl Default for ControlSettings {
    fn default() -> Self { Self { defaults: Props::new(), refresh_seconds: 900, timeout_seconds: 10, apply: Apply::default(), details: Props::new(), debug: false } }
}

/// Where a value comes from, for a debug screen.
#[derive(Serialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Source { Server, Default, None }

#[derive(Serialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Refreshed {
    /// New values arrived. With [`Apply::NextStart`] they wait for `apply()`.
    Changed,
    Same,
    /// Not asked, because it is too soon or the server asked to wait. Or asked, and there was no answer in the given time.
    Waiting,
    Failed,
}

#[derive(Serialize, Clone, Default, PartialEq, Eq, Debug)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct ConfigInfo {
    /// When the server last answered, in milliseconds since 1970.
    pub last_answer: Option<i64>,
    /// Why the last question failed.
    pub problem: Option<String>,
    /// New values wait for `apply()` or the next start.
    pub waiting: bool,
}

#[derive(Default)]
struct Known { now: Props, latest: Props, defaults: Props, last_answer: Option<i64>, problem: Option<String> }

type Listener = Arc<dyn Fn(&[String]) + Send + Sync>;

/// Reads values and says what they are worth. Every read takes a default, or `None` to use the one from the settings.
pub struct Controls { known: Mutex<Known>, listeners: Arc<Mutex<Vec<(uuid::Uuid, Listener)>>>, jobs: Sender<Job> }

/// The values over the defaults.
fn over(defaults: &Props, values: &Props) -> Props {
    let mut all = defaults.clone();
    all.extend(values.clone());
    all
}

impl Controls {
    pub(crate) fn new(settings: &ControlSettings, saved: &Saved, jobs: Sender<Job>) -> Self {
        let known = Known { now: saved.values.clone(), latest: saved.values.clone(), defaults: settings.defaults.clone(), last_answer: saved.at, problem: None };
        Self { known: Mutex::new(known), listeners: Arc::default(), jobs }
    }

    fn read<T>(&self, key: &str, default: Option<T>, empty: T, fits: impl Fn(&Value) -> Option<T>) -> T {
        let known = lock(&self.known);
        let find = |values: &Props| values.get(key).and_then(&fits);
        find(&known.now).or(default).or_else(|| find(&known.defaults)).unwrap_or(empty)
    }

    pub fn bool(&self, key: &str, default: impl Into<Option<bool>>) -> bool { self.read(key, default.into(), false, Value::as_bool) }
    pub fn text<'a>(&self, key: &str, default: impl Into<Option<&'a str>>) -> String { self.read(key, default.into().map(String::from), String::new(), |v| v.as_str().map(String::from)) }
    pub fn number(&self, key: &str, default: impl Into<Option<f64>>) -> f64 { self.read(key, default.into(), 0.0, Value::as_f64) }
    /// 20.0 is a whole number too. 20.5 gives the default.
    pub fn whole_number(&self, key: &str, default: impl Into<Option<i64>>) -> i64 {
        // Above 2^53 a number with a point is no longer exact.
        self.read(key, default.into(), 0, |v| v.as_i64().or_else(|| v.as_f64().filter(|f| f.fract() == 0.0 && f.abs() <= 9e15).map(|f| f as i64)))
    }
    pub fn json(&self, key: &str, default: impl Into<Option<Value>>) -> Value { self.read(key, default.into(), Value::Null, |v| Some(v.clone())) }

    /// The values that count now, over the defaults from the settings.
    pub fn all(&self) -> Props { let known = lock(&self.known); over(&known.defaults, &known.now) }

    pub fn source(&self, key: &str) -> Source {
        let known = lock(&self.known);
        if known.now.contains_key(key) { Source::Server } else if known.defaults.contains_key(key) { Source::Default } else { Source::None }
    }

    /// Asks now, at most once in 10 seconds, and waits for the answer no longer than `wait`. Call it away from the interface, or with [`Duration::ZERO`].
    pub fn refresh(&self, wait: Duration) -> Refreshed {
        let (tell, told) = channel();
        let _ = self.jobs.send(Box::new(|core| core.refresh(tell)));
        told.recv_timeout(wait).unwrap_or_else(|e| if e == RecvTimeoutError::Timeout { Refreshed::Waiting } else { Refreshed::Failed })
    }

    /// Values that arrived count from now on. Says whether one changed.
    pub fn apply(&self) -> bool {
        let latest = lock(&self.known).latest.clone();
        self.count(latest)
    }

    /// `listener` is told which keys changed, whenever new values start to count. It runs on the thread of the library or of `apply()`, and should not wait.
    /// Call what is returned to stop listening. A clone of `Dwell` inside it keeps the library running until then.
    pub fn on_change(&self, listener: impl Fn(&[String]) + Send + Sync + 'static) -> impl FnOnce() + Send + 'static {
        let id = uuid::Uuid::new_v4();
        lock(&self.listeners).push((id, Arc::new(listener)));
        let listeners = self.listeners.clone();
        move || lock(&listeners).retain(|(i, _)| *i != id)
    }

    pub fn info(&self) -> ConfigInfo {
        let k = lock(&self.known);
        ConfigInfo { last_answer: k.last_answer, problem: k.problem.clone(), waiting: k.now != k.latest }
    }

    fn count(&self, values: Props) -> bool {
        let (before, after) = {
            let mut known = lock(&self.known);
            let before = over(&known.defaults, &known.now);
            known.now = values;
            (before, over(&known.defaults, &known.now))
        };
        let gone = before.keys().filter(|k| !after.contains_key(*k));
        let keys: Vec<String> = after.iter().filter(|(k, v)| before.get(*k) != Some(v)).map(|(k, _)| k).chain(gone).cloned().collect();
        if keys.is_empty() { return false }
        // Not while the list is locked: a listener may use the controls itself.
        let listeners: Vec<Listener> = lock(&self.listeners).iter().map(|(_, l)| l.clone()).collect();
        for listener in listeners { let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| listener(&keys))); }
        true
    }

    /// What a page behind the bridge needs to read values by itself.
    pub(crate) fn snapshot(&self) -> Value {
        let info = self.info();
        let known = lock(&self.known);
        serde_json::json!({ "values": known.now, "defaults": known.defaults, "info": info })
    }
}

/// The last answer, whole, with the tag that names it.
#[derive(Serialize, Deserialize, Clone, Default, Debug)]
#[serde(default)]
pub struct Saved { pub values: Props, pub etag: Option<String>, pub at: Option<i64> }

/// When to ask. This has a wait of its own, apart from events.
pub struct Asking {
    /// An answer is missing: at the start, after a failure and after a change of the details.
    pub missing: bool,
    /// The last question, on the clock that only counts forward.
    pub asked: Option<i64>,
    pub pace: Pace,
    /// Who waits for the answer in `refresh`.
    callers: Vec<Sender<Refreshed>>,
}

impl Asking { pub fn new() -> Self { Self { missing: true, asked: None, pace: Pace::default(), callers: Vec::new() } } }

/// Kinds of details that a line can ask for.
pub fn good_details(details: Props) -> Props {
    let (good, other): (Props, Props) = details.into_iter().partition(|(_, v)| v.is_string() || v.is_number() || v.is_boolean());
    check::discard(Value::Object(other));
    good.into_iter().take(100).collect()
}

impl Core {
    pub fn set_details(&mut self, details: Props) {
        let details = good_details(details);
        if details == self.config.controls.details { return }
        self.config.controls.details = details;
        self.asking.missing = true;
    }

    pub fn refresh(&mut self, caller: Sender<Refreshed>) {
        let now = self.world.at().forward;
        if self.url.is_err() { let _ = caller.send(Refreshed::Failed); return }
        if !matches!(self.busy, Some(Busy::Controls)) {
            if self.asking.pace.server_said_wait(now) || self.asking.asked.is_some_and(|t| now < t + PAUSE) { let _ = caller.send(Refreshed::Waiting); return }
            self.asking.missing = true;
            self.asking.pace.hurry();
        }
        self.asking.callers.push(caller);
    }

    /// When to ask next. None while nobody uses the app and nothing is missing.
    pub fn ask_at(&self, now: i64) -> Option<i64> {
        let settings = &self.config.controls;
        let every = settings.refresh_seconds.clamp(if settings.debug { 10 } else { 60 }, 86_400) as i64 * 1000;
        let after = if self.asking.missing { PAUSE } else if self.in_use { every } else { return None };
        let due = self.asking.asked.map_or(now, |t| t + after);
        Some(due.max(self.asking.pace.until(now).unwrap_or(due)))
    }

    pub fn ask(&mut self) -> Next {
        self.asking.asked = Some(self.world.at().forward);
        self.asking.missing = false;
        self.busy = Some(Busy::Controls);
        let (c, etag) = (&self.config, self.state.controls.etag.clone());
        let body = ConfigRequest { install: self.state.install, platform: c.platform, version: c.version.clone(), language: c.language.clone(), system: c.system.clone(), system_version: c.system_version.clone(), details: c.controls.details.clone() };
        let Next::Send(mut request) = self.request("/v1/config", &body) else { return Next::Wait(None) };
        request.etag = etag;
        request.timeout = Duration::from_secs(self.config.controls.timeout_seconds.clamp(1, 30));
        Next::Send(request)
    }

    pub fn controls_answered(&mut self, at: At, a: Answer) {
        let old = &self.state.controls;
        let new = match answer::config(&a) {
            Do::Done(mut config) => {
                // Such a value could be read here, but not from the state file, which would then lose everything else in it.
                config.values.retain(|_, v| !check::deeper(std::iter::once(&*v), LEVELS));
                Ok(Saved { values: config.values, etag: a.etag.clone(), at: Some(at.ts) })
            }
            Do::Keep if old.etag.is_some() => Ok(Saved { at: Some(at.ts), ..old.clone() }),
            other => Err(other),
        };
        let shared = self.shared.clone();
        let result = match new {
            Ok(new) => {
                let result = if new.values == old.values { Refreshed::Same } else { Refreshed::Changed };
                self.asking.pace.ok();
                let mut known = lock(&shared.controls.known);
                (known.latest, known.last_answer, known.problem) = (new.values.clone(), new.at, None);
                drop(known);
                self.state.controls = new;
                self.save();
                if self.config.controls.apply == Apply::AtOnce { shared.controls.apply(); }
                result
            }
            Err(todo) => {
                self.asking.missing = true;
                self.asking.pace.hold(&todo, at.forward, self.world.random());
                lock(&shared.controls.known).problem = Some(why(&a));
                Refreshed::Failed
            }
        };
        for caller in self.asking.callers.drain(..) { let _ = caller.send(result); }
    }
}
