//! What an answer of the server means, and how long to wait.
use crate::world::Answer;
use dwell_contract::{Config, Receipt};
use uuid::Uuid;

const DAY: u64 = 86_400;

#[derive(Debug, PartialEq)]
pub enum Do<T> {
    /// Done, with what the answer said.
    Done(T),
    /// Will never be valid.
    Drop,
    /// Too large.
    Split,
    /// The token was too old when it arrived. A fresh one may do.
    Fresh,
    /// This visitor is somebody else.
    NewVisitor,
    /// Nothing changed.
    Keep,
    /// The server says not before so many seconds.
    Wait(u64),
    BackOff,
}

fn other<T>(a: &Answer) -> Do<T> {
    match a.status {
        401 | 403 => Do::Wait(DAY),
        // Never 0, which would ask without a pause.
        429 | 503 => a.retry_after.as_ref().and_then(|s| s.trim().parse::<u64>().ok()).map_or(Do::BackOff, |s| Do::Wait(s.clamp(1, DAY))),
        _ => Do::BackOff,
    }
}

fn json(a: &Answer) -> serde_json::Value { serde_json::from_slice(&a.body).unwrap_or_default() }

/// Only an answer that names what was sent comes from Dwell. A login page says 200 too.
fn names(a: &Answer, field: &str, id: Uuid) -> bool {
    a.status == 200 && json(a).get(field).and_then(|v| v.as_str()?.parse().ok()) == Some(id)
}

/// Whether the person said no to analytics, here or on another device. Purposes this library does not know change nothing.
fn refused(a: &Answer) -> bool { json(a).get("refused_purposes").and_then(|v| v.as_array()).is_some_and(|all| all.iter().any(|p| p == "analytics")) }

/// Whether a 403 gives this reason.
pub fn because(a: &Answer, word: &str) -> bool { a.status == 403 && json(a).get("error").is_some_and(|e| e == word) }

pub fn batch(a: &Answer, id: Uuid) -> Do<Receipt> {
    match a.status {
        200 => serde_json::from_slice::<Receipt>(&a.body).ok().filter(|r| r.batch == id).map_or(Do::BackOff, Do::Done),
        413 => Do::Split,
        _ => other(a),
    }
}

/// Done says whether analytics is refused.
pub fn link(a: &Answer, visitor: Uuid) -> Do<bool> {
    match a.status {
        _ if names(a, "visitor", visitor) => Do::Done(refused(a)),
        _ if because(a, "expired") => Do::Fresh,
        403 | 422 => Do::Drop,
        409 => Do::NewVisitor,
        _ => other(a),
    }
}

/// Done says whether analytics is refused.
pub fn consent(a: &Answer, install: Uuid) -> Do<bool> {
    match a.status {
        _ if names(a, "install", install) => Do::Done(refused(a)),
        422 => Do::Drop,
        _ => other(a),
    }
}

pub fn feedback(a: &Answer, id: Uuid) -> Do<()> {
    match a.status {
        _ if names(a, "id", id) => Do::Done(()),
        422 => Do::Drop,
        _ => other(a),
    }
}

pub fn config(a: &Answer) -> Do<Config> {
    match a.status {
        200 => serde_json::from_slice(&a.body).map_or(Do::BackOff, Do::Done),
        304 => Do::Keep,
        _ => other(a),
    }
}

/// When the same server may be asked again. Times are on the clock that only counts forward.
#[derive(Default)]
pub struct Pace { failures: u32, until: Option<i64>, by_server: bool }

impl Pace {
    pub fn ok(&mut self) { *self = Self::default() }

    pub fn back_off(&mut self, now: i64, random: f64) {
        self.failures = self.failures.saturating_add(1);
        let most = 2f64.powi(self.failures.min(20) as i32 - 1) * 10.0;
        self.until = Some(now + (most.min(3600.0) * (0.5 + random / 2.0) * 1000.0) as i64);
        self.by_server = false;
    }

    pub fn wait(&mut self, seconds: u64, now: i64, random: f64) {
        self.until = Some(now + (seconds as f64 * (1.0 + random / 2.0) * 1000.0) as i64);
        self.by_server = true;
    }

    pub fn hold<T>(&mut self, todo: &Do<T>, now: i64, random: f64) {
        if let Do::Wait(seconds) = todo { self.wait(*seconds, now, random) } else { self.back_off(now, random) }
    }

    /// Ends a wait that the server did not ask for.
    pub fn hurry(&mut self) { if !self.by_server { self.until = None } }

    /// The time before which nothing is sent, if it is still to come.
    pub fn until(&self, now: i64) -> Option<i64> { self.until.filter(|t| *t > now) }
    pub fn server_said_wait(&self, now: i64) -> bool { self.by_server && self.until(now).is_some() }
}
