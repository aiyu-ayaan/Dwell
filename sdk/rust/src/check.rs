//! What the server would refuse is not saved. The server checks the same again.
use crate::{Props, Value};
use dwell_contract::{Feedback, FeedbackKind};

const LATEST_CLOCK: i64 = 4_102_444_800_000; // the year 2100

pub fn version(version: &str) -> bool { version.chars().count() <= 50 && !version.contains('\0') }

/// The server reads only so many levels, and refuses a whole batch for one event that is deeper.
const LEVELS: usize = 20;

/// Whether a list or group inside is deeper than `levels`. Without calling itself, because a very deep value would use up the stack.
pub fn deeper<'a>(values: impl Iterator<Item = &'a Value>, levels: usize) -> bool {
    let mut open: Vec<(&Value, usize)> = values.map(|v| (v, 1)).collect();
    while let Some((value, level)) = open.pop() {
        match value {
            Value::Array(_) | Value::Object(_) if level > levels => return true,
            Value::Array(inside) => open.extend(inside.iter().map(|v| (v, level + 1))),
            Value::Object(inside) => open.extend(inside.values().map(|v| (v, level + 1))),
            _ => {}
        }
    }
    false
}

/// Frees a value of any depth. Rust frees the levels inside each other, and that uses up the stack.
pub fn discard(value: Value) {
    let mut left = vec![value];
    while let Some(value) = left.pop() {
        match value { Value::Array(inside) => left.extend(inside), Value::Object(inside) => left.extend(inside.into_iter().map(|(_, v)| v)), _ => {} }
    }
}

pub fn event(name: &str, props: &Props, version: &str, ts: i64) -> bool {
    !name.trim().is_empty() && name.chars().count() <= 100 && self::version(version) && (0..LATEST_CLOCK).contains(&ts)
        && !deeper(props.values(), LEVELS - 1)
        && serde_json::to_vec(props).is_ok_and(|p| p.len() <= 8 * 1024)
}

pub fn feedback(f: &Feedback) -> bool {
    f.score.is_none_or(|s| (1..=5).contains(&s)) && version(&f.version) && f.message.chars().count() <= 5000 && !f.message.contains('\0')
        && if f.kind == FeedbackKind::Rating { f.score.is_some() } else { !f.message.trim().is_empty() }
}
