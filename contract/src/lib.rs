//! The format between apps and the server. MIT, shared by the server and the Rust SDK.
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Event {
    pub event_id: uuid::Uuid,
    /// Milliseconds since 1970 on the device clock. Never changes on a retry.
    pub ts: i64,
    /// Kept with the event, so events that wait after a sign-out stay with the visitor they belong to.
    pub visitor: uuid::Uuid,
    pub session: uuid::Uuid,
    pub name: String,
    /// The app's version when the event happened, which can be older than the version that sends it.
    pub version: String,
    #[serde(default)]
    pub props: serde_json::Map<String, serde_json::Value>,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Platform { Web, Desktop, Android }

impl Platform {
    pub fn name(self) -> &'static str { match self { Self::Web => "web", Self::Desktop => "desktop", Self::Android => "android" } }
}

#[derive(Serialize, Deserialize)]
pub struct Batch {
    pub batch: uuid::Uuid,
    /// The device clock when sending. The server compares it with its own clock.
    pub sent_at: i64,
    pub install: uuid::Uuid,
    pub platform: Platform,
    pub events: Vec<Event>,
}

/// The server's answer. Only an answer that names the batch lets a device delete events.
#[derive(Serialize, Deserialize, Debug)]
pub struct Receipt {
    pub batch: uuid::Uuid,
    pub accepted: usize,
    /// These will never be valid. The device deletes and counts them.
    #[serde(default)]
    pub refused: Vec<uuid::Uuid>,
}

/// Asks which values the controls have for this install.
#[derive(Serialize, Deserialize, Debug)]
pub struct ConfigRequest {
    pub install: uuid::Uuid,
    pub platform: Platform,
    pub version: String,
    /// As the system gives it, for example "de" or "pt-BR".
    #[serde(default)]
    pub language: String,
    /// windows, macos, linux, android, ios or chromeos.
    #[serde(default)]
    pub system: String,
    /// The version of the system, for example "15" or "10.0.22631".
    #[serde(default)]
    pub system_version: String,
    /// What the app itself knows, for example {"plan": "pro"}. Text, numbers, true and false. Used for this answer and never stored.
    #[serde(default)]
    pub details: serde_json::Map<String, serde_json::Value>,
}

/// Final values. The rules stay on the server.
#[derive(Serialize, Deserialize, Debug)]
pub struct Config { pub values: serde_json::Map<String, serde_json::Value> }

/// Says who signed in, so that one person on several devices counts once.
#[derive(Serialize, Deserialize, Debug)]
pub struct Identify {
    pub install: uuid::Uuid,
    pub visitor: uuid::Uuid,
    pub platform: Platform,
    /// A JWT: the ID token of the app's login service (RS256, ES256), or one that the company's backend signed (HS256). `sub` is the ID of the person.
    pub token: String,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum FeedbackKind { Problem, Idea, Rating, Other }

#[derive(Serialize, Deserialize, Debug)]
pub struct Feedback {
    /// Never changes on a retry.
    pub id: uuid::Uuid,
    pub install: uuid::Uuid,
    pub platform: Platform,
    pub version: String,
    pub kind: FeedbackKind,
    /// 1 to 5. A rating needs it, the others may have it.
    #[serde(default)]
    pub score: Option<i16>,
    /// Only a rating may leave it empty.
    #[serde(default)]
    pub message: String,
}
