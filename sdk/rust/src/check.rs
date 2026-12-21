//! What the server would refuse is not saved. The server checks the same again.
use crate::Props;

const LATEST_CLOCK: i64 = 4_102_444_800_000; // the year 2100

pub fn version(version: &str) -> bool { version.chars().count() <= 50 && !version.contains('\0') }

pub fn event(name: &str, props: &Props, version: &str, ts: i64) -> bool {
    !name.trim().is_empty() && name.chars().count() <= 100 && self::version(version) && (0..LATEST_CLOCK).contains(&ts)
        && serde_json::to_vec(props).is_ok_and(|p| p.len() <= 8 * 1024)
}
