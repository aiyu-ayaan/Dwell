//! What the server would refuse is not saved. The server checks the same again.
use crate::Props;
use dwell_contract::{Feedback, FeedbackKind};

const LATEST_CLOCK: i64 = 4_102_444_800_000; // the year 2100

pub fn version(version: &str) -> bool { version.chars().count() <= 50 && !version.contains('\0') }

pub fn event(name: &str, props: &Props, version: &str, ts: i64) -> bool {
    !name.trim().is_empty() && name.chars().count() <= 100 && self::version(version) && (0..LATEST_CLOCK).contains(&ts)
        && serde_json::to_vec(props).is_ok_and(|p| p.len() <= 8 * 1024)
}

pub fn feedback(f: &Feedback) -> bool {
    f.score.is_none_or(|s| (1..=5).contains(&s)) && version(&f.version) && f.message.chars().count() <= 5000 && !f.message.contains('\0')
        && if f.kind == FeedbackKind::Rating { f.score.is_some() } else { !f.message.trim().is_empty() }
}
