//! Sends events, sign-ins and feedback of an app to a Dwell server, and reads its remote controls.
//!
//! Nothing is recorded before [`Dwell::set_consent`]`(true)`. The README has a guide.
//!
//! ```no_run
//! use dwell::{Config, Dwell, props};
//! let dwell = Dwell::start(Config::new("https://dwell.example.com", "app_...", "1.0.0", "/folder/of/the/app"));
//! dwell.set_consent(true);
//! dwell.track("document_exported", props! { "format" => "pdf" });
//! let limit = dwell.config().whole_number("upload_limit_mb", 20);
//! ```
mod answer;
mod bridge;
mod check;
mod controls;
mod core;
mod login;
mod people;
mod queue;
mod run;
mod state;
mod world;

pub use controls::{Apply, ConfigInfo, ControlSettings, Controls, Refreshed, Source};
pub use dwell_contract::{FeedbackKind, Platform};
pub use login::Login;
pub use serde_json::Value;
pub use state::Dropped;
use core::{Core, Shared};
use dwell_contract::Feedback;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError, atomic::Ordering::SeqCst, mpsc::{Receiver, channel}};
use std::thread::ThreadId;
use std::time::{Duration, Instant};
use uuid::Uuid;
use world::{Real, World};

/// Custom fields of an event, made with [`props!`].
pub type Props = serde_json::Map<String, Value>;

/// The event that says how many events were lost.
const DROPPED: &str = "events_dropped";

/// Fields with a name and a value: `props! { "format" => "pdf", "pages" => 12 }`.
#[macro_export]
macro_rules! props {
    ($($name:expr => $value:expr),* $(,)?) => {{
        #[allow(unused_mut)]
        let mut props = $crate::Props::new();
        $(props.insert(($name).into(), $crate::Value::from($value));)*
        props
    }};
}

/// What an app says once, at the start.
#[derive(Clone, Debug)]
pub struct Config {
    url: String,
    app_key: String,
    version: String,
    folder: PathBuf,
    platform: Platform,
    language: String,
    system: String,
    system_version: String,
    controls: ControlSettings,
    max_bytes: u64,
    login: Option<login::Ask>,
}

impl Config {
    /// `folder` is where the app keeps its own data. Dwell makes a folder `dwell` in it.
    pub fn new(url: impl Into<String>, app_key: impl Into<String>, version: impl Into<String>, folder: impl Into<PathBuf>) -> Self {
        Self { url: url.into(), app_key: app_key.into(), version: version.into(), folder: folder.into(), platform: Platform::Desktop, language: String::new(), system: std::env::consts::OS.into(), system_version: String::new(), controls: ControlSettings::default(), max_bytes: 50 << 20, login: None }
    }
    /// With the `dwell-services.json` from the admin app, for example `include_str!("../dwell-services.json")`.
    /// A broken one does not fail here: nothing is sent, and [`Dwell::status`] says that the address cannot be used.
    pub fn from_file(json: &str, version: impl Into<String>, folder: impl Into<PathBuf>) -> Self {
        let file: Value = serde_json::from_str(json).unwrap_or_default();
        let text = |name: &str| file[name].as_str().unwrap_or_default().to_owned();
        Self::new(text("url"), text("appKey"), version, folder)
    }
    /// Desktop, unless said otherwise.
    pub fn platform(self, platform: Platform) -> Self { Self { platform, ..self } }
    /// As the system gives it, for example "pt-BR". Without it, lines of controls about languages do not fit.
    pub fn language(self, language: impl Into<String>) -> Self { Self { language: language.into(), ..self } }
    /// windows, macos, linux, android, ios or chromeos. Known without being said.
    pub fn system(self, system: impl Into<String>) -> Self { Self { system: system.into(), ..self } }
    /// Numbers and dots, for example "10.0.22631".
    pub fn system_version(self, version: impl Into<String>) -> Self { Self { system_version: version.into(), ..self } }
    pub fn controls(self, controls: ControlSettings) -> Self { Self { controls, ..self } }
    /// How to find out who is signed in. The library then follows the login by itself, and the app calls neither `identify` nor `reset`.
    ///
    /// `token` is called on a thread of its own, so it may wait for the network, at most 10 seconds. `true` asks for a new token instead of a saved one.
    /// It is asked at the start, when the app comes to the front, after a yes, every 5 minutes in use, and after [`Dwell::login_changed`]. Never without consent.
    pub fn login(self, token: impl Fn(bool) -> Login + Send + Sync + 'static) -> Self { Self { login: Some(login::Ask(Arc::new(token))), ..self } }
}

/// How long a call may wait for the disk.
const LAST_SAVE: Duration = Duration::from_secs(1);

/// The library, running. Clones are the same one. Nothing here fails, and only [`close`](Self::close) and [`Controls::refresh`] wait, and [`set_consent`](Self::set_consent) for the disk.
#[derive(Clone)]
pub struct Dwell(Arc<Inner>);

struct Inner { shared: Arc<Shared>, world: Arc<dyn World>, install: Uuid, platform: Platform, version: String, refusal: PathBuf, thread: OnceLock<ThreadId> }

impl Dwell {
    /// Always gives a working object. If the folder cannot be used it works from memory, and [`status`](Self::status) says so.
    pub fn start(config: Config) -> Self { Self::start_in(config, Arc::new(Real::new())) }

    fn start_in(config: Config, world: Arc<dyn World>) -> Self {
        let (jobs, work) = channel();
        let core = Core::new(config, world.clone(), jobs);
        let dwell = Self::of(&core, world);
        match std::thread::Builder::new().name("dwell".into()).spawn(move || run::run(core, work)) {
            Ok(thread) => { let _ = dwell.0.thread.set(thread.thread().id()); }
            Err(e) => {
                let mut status = lock(&dwell.0.shared.status);
                (status.saved, status.problem) = (false, Some(format!("nothing is recorded: {e}")));
            }
        }
        dwell
    }

    fn of(core: &Core, world: Arc<dyn World>) -> Self {
        Self(Arc::new(Inner { shared: core.shared.clone(), world, install: core.state.install, platform: core.config.platform, version: core.config.version.clone(), refusal: state::refusal(&core.config.folder), thread: OnceLock::new() }))
    }

    /// Remembered: it is on the disk when this returns, which takes a moment and at most a second. Before the first `true` no event is kept or sent. `false` deletes what waits, and counts for every process that uses the folder. The server gets the choice too: a no of somebody who is signed in counts on all their devices.
    pub fn set_consent(&self, analytics: bool) {
        let (at, (tell, told)) = (self.0.world.at(), channel());
        self.0.shared.answers.fetch_add(1, SeqCst);
        let saved = state::save_answer(&self.0.refusal, analytics);
        self.0.tell(move |core| { core.consent(at, analytics, saved); core.settle(); drop(tell) });
        self.0.wait(told, LAST_SAVE);
    }

    /// Something a person did. `props` are custom fields, up to 8 KB and 20 levels. Never put names, email addresses or passwords in them.
    pub fn track(&self, name: impl Into<String>, props: Props) {
        let (at, id, name) = (self.0.world.at(), Uuid::now_v7(), name.into());
        let props = if check::event(&name, &props, &self.0.version, at.ts) { Some(props) } else { check::discard(Value::Object(props)); None };
        self.0.tell(move |core| core.track(at, id, &name, props));
    }

    /// Somebody signed in or out, so ask the [`login`](Config::login) now. Without this the library notices it within 5 minutes of use, and what happens until then belongs to the person before.
    pub fn login_changed(&self) { self.0.tell(Core::login_changed) }

    /// For a login that the library cannot ask, for example one in a page: call it at the start, after each sign-in and sign-out, and when [`Status::needs_token`] is true.
    pub fn login_says(&self, login: Login) { self.0.tell(move |core| core.login_says(login)) }

    /// Only without a [`login`](Config::login). After a sign-in, with the token from your backend. An app can call it at each start. Does nothing before consent.
    pub fn identify(&self, token: impl Into<String>) {
        let token = token.into();
        self.0.tell(move |core| core.identify(token));
    }

    /// Only without a [`login`](Config::login). At sign-out: the next person is somebody else.
    pub fn reset(&self) { self.0.tell(Core::reset) }

    /// Saves it for sending, also without consent, and says at once whether it is valid. A rating needs a score from 1 to 5, the others a message of at most 5,000 characters.
    pub fn feedback(&self, kind: FeedbackKind, score: Option<i16>, message: impl Into<String>) -> bool {
        let Inner { install, platform, version, .. } = &*self.0;
        let f = Feedback { id: Uuid::now_v7(), install: *install, platform: *platform, version: version.clone(), kind, score, message: message.into(), system: String::new(), system_version: String::new(), device: String::new(), language: String::new() };
        let good = check::feedback(&f);
        if good { self.0.tell(move |core| core.feedback(f)) }
        good
    }

    /// The remote controls.
    pub fn config(&self) -> &Controls { &self.0.shared.controls }

    /// What the app knows about itself, for lines of controls. Replaces what was said before.
    pub fn set_details(&self, details: Props) { self.0.tell(move |core| core.set_details(details)) }

    /// Whether somebody uses the app now: its window is in front, and there was input in the last 5 minutes. Time of use is measured from this. Away for less than a second, as between two windows of the app, does not count.
    pub fn set_in_use(&self, in_use: bool) {
        let at = self.0.world.at();
        self.0.tell(move |core| core.use_changed(at, in_use));
    }

    /// For a debug screen. A call from this moment may not show yet, and events of the last run show a moment after the start.
    pub fn status(&self) -> Status {
        let mut status = lock(&self.0.shared.status).clone();
        // The thread may still wait for a slow disk.
        status.consent &= state::answer(&self.0.refusal).is_none_or(|said| said.yes);
        status
    }

    /// Sends now, unless the server asked to wait. Does not wait for it.
    pub fn flush(&self) { self.0.tell(Core::flush) }

    /// Call it when the app ends. Tries to send what waits, no longer than `wait`. The rest is on the disk for the next start. Later calls do nothing.
    pub fn close(&self, wait: Duration) { self.0.close(wait) }
}

impl Inner {
    fn tell(&self, job: impl FnOnce(&mut Core) + Send + 'static) { let _ = self.shared.jobs.send(Box::new(job)); }

    fn close(&self, wait: Duration) {
        let wait = wait.min(Duration::from_secs(3600));
        let (at, until, (tell, told)) = (self.world.at(), Instant::now() + wait, channel());
        self.tell(move |core| core.close(at, until, tell));
        self.wait(told, wait + LAST_SAVE);
    }

    /// Until the thread is done. In a listener this is that thread, which cannot wait for itself.
    fn wait(&self, told: Receiver<()>, most: Duration) {
        if self.thread.get() != Some(&std::thread::current().id()) { let _ = told.recv_timeout(most); }
    }
}

/// The last clone is gone: everything goes to the disk, and nothing more is sent.
impl Drop for Inner { fn drop(&mut self) { self.close(Duration::ZERO) } }

/// For a debug screen.
#[derive(serde::Serialize, Clone, Default, Debug)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct Status {
    /// Whether the person agreed. Before that nothing is recorded.
    pub consent: bool,
    /// The person said no on another device, so nothing is recorded here either. The app may ask again.
    pub refused_elsewhere: bool,
    /// The token of the login was too old. Only for [`Dwell::login_says`]: call it with a new one.
    pub needs_token: bool,
    /// Events that are not sent yet.
    pub waiting: usize,
    /// Choices about consent, sign-in links and feedback that are not sent yet.
    pub messages: usize,
    /// Lost events since the last report about them.
    pub dropped: Dropped,
    /// When a request last succeeded, in milliseconds since 1970.
    pub last_sent: Option<i64>,
    /// The last thing that went wrong, until it works again.
    pub problem: Option<String>,
    /// False when the storage cannot be used, so what waits is lost when the app ends.
    pub saved: bool,
}

/// A panic in a listener must not end the library.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> { mutex.lock().unwrap_or_else(PoisonError::into_inner) }

#[cfg(test)]
mod tests;

#[cfg(test)]
mod file_tests {
    use super::Config;

    #[test]
    fn the_file_from_the_admin_app_is_read_and_a_broken_one_does_not_fail() {
        let read = Config::from_file(r#"{"app":"A","url":"https://d.example","appKey":"app_1","later":2}"#, "1", "f");
        assert_eq!((read.url.as_str(), read.app_key.as_str()), ("https://d.example", "app_1"));
        for broken in ["", "[]", "{\"url\":3}"] { assert_eq!(Config::from_file(broken, "1", "f").url, ""); }
    }
}
