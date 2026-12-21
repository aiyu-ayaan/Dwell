//! Rust SDK. So far: consent, sessions and events, without the thread that runs them.
mod answer;
mod check;
mod controls;
mod core;
mod people;
mod queue;
mod state;
mod world;

pub use controls::{Apply, ConfigInfo, ControlSettings, Controls, Refreshed, Source};
pub use dwell_contract::{FeedbackKind, Platform};
pub use serde_json::Value;
pub use state::Dropped;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};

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
}

impl Config {
    /// `folder` is where the app keeps its own data. Dwell makes a folder `dwell` in it.
    pub fn new(url: impl Into<String>, app_key: impl Into<String>, version: impl Into<String>, folder: impl Into<PathBuf>) -> Self {
        Self { url: url.into(), app_key: app_key.into(), version: version.into(), folder: folder.into(), platform: Platform::Desktop, language: String::new(), system: std::env::consts::OS.into(), system_version: String::new(), controls: ControlSettings::default(), max_bytes: 50 << 20 }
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
}

/// For a debug screen.
#[derive(serde::Serialize, Clone, Default, Debug)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct Status {
    /// Whether the person agreed. Before that nothing is recorded.
    pub consent: bool,
    /// Events that are not sent yet.
    pub waiting: usize,
    /// Sign-in links and feedback that are not sent yet.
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
