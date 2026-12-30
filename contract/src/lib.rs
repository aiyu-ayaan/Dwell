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
    /// Visitors of this batch who were deleted. A device that still uses one starts a new visitor. Missing when empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub deleted_visitors: Vec<uuid::Uuid>,
    /// Visitors of this batch whose person said no to analytics on another device. Missing when empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub refused_visitors: Vec<uuid::Uuid>,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Purpose { Analytics, Promotions }

impl Purpose {
    pub fn name(self) -> &'static str { match self { Self::Analytics => "analytics", Self::Promotions => "promotions" } }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug)]
pub struct Choice {
    pub purpose: Purpose,
    pub agreed: bool,
    /// When the person chose, in milliseconds since 1970 on the device clock. Never changes on a retry.
    pub at: i64,
}

/// What the person allows on this device.
#[derive(Serialize, Deserialize, Debug)]
pub struct Consent {
    pub install: uuid::Uuid,
    /// Only while somebody is signed in and linked. Then a no counts on all their devices.
    #[serde(default)]
    pub visitor: Option<uuid::Uuid>,
    pub platform: Platform,
    /// The device clock when sending.
    pub sent_at: i64,
    pub choices: Vec<Choice>,
}

/// Names the install, like the receipt of a batch.
#[derive(Serialize, Deserialize, Debug)]
pub struct ConsentAnswer {
    pub install: uuid::Uuid,
    /// What is refused here, also when the person said so on another device.
    pub refused_purposes: Vec<Purpose>,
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
    // The device it was written on. All four are optional: older libraries do not send them.
    /// windows, macos, linux, android, ios or chromeos.
    #[serde(default)]
    pub system: String,
    #[serde(default)]
    pub system_version: String,
    /// The model of a phone, for example "Google Pixel 9", or the browser, for example "Firefox 140".
    #[serde(default)]
    pub device: String,
    #[serde(default)]
    pub language: String,
}
