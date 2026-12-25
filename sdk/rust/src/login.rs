//! Follows the login of the app, so that it calls neither `identify` nor `reset`.
use crate::core::Core;
use crate::people::subject;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::time::{Duration, Instant};

const EVERY: i64 = 5 * 60_000;
const TIMEOUT: Duration = Duration::from_secs(10);

/// Who is signed in, as the app's own login knows it.
#[derive(Clone, PartialEq, Eq)]
pub enum Login {
    /// The ID token of the login service, or the token your backend signed for Dwell.
    Token(String),
    /// Nobody. The next person is somebody else.
    Nobody,
    /// Not ready yet, offline, or an error. This never signs anybody out.
    Unknown,
}

/// Without the token, so that it is in no log.
impl std::fmt::Debug for Login {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.write_str(match self { Self::Token(_) => "Token(…)", Self::Nobody => "Nobody", Self::Unknown => "Unknown" }) }
}

#[derive(Clone)]
pub struct Ask(pub Arc<dyn Fn(bool) -> Login + Send + Sync>);
impl std::fmt::Debug for Ask { fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.write_str("Ask") } }

pub struct Following {
    ask: Option<Ask>,
    /// The app gave its login, so `identify` and `reset` do nothing.
    pub on: bool,
    /// Ask at the next turn.
    pub wanted: bool,
    /// The last question, on the clock that only counts forward.
    asked: Option<i64>,
    running: bool,
    /// Somebody the server refused may be tried once more after a start.
    pub retry: bool,
    /// `identify` or `reset` was called all the same.
    pub ignored: bool,
}

impl Following { pub fn new(ask: Option<Ask>) -> Self { Self { on: ask.is_some(), ask, wanted: true, asked: None, running: false, retry: true, ignored: false } } }

impl Core {
    /// Asks when it is time, and says when the next time is. Goes on after a no from another device, because somebody else may sign in here.
    pub fn ask_login(&mut self, now: i64) -> Option<i64> {
        let Ask(ask) = self.login.ask.clone()?;
        // shortcut: a login that never answers is not asked again until the next start, a thread for each question when that matters
        if !self.state.analytics || self.closing.is_some() || self.login.running { return None }
        let due = if self.login.wanted { now } else if self.in_use { self.login.asked.map_or(now, |t| t + EVERY) } else { return None };
        if due > now { return Some(due) }
        (self.login.wanted, self.login.asked, self.login.running) = (false, Some(now), true);
        let (fresh, jobs) = (self.needs_token(), self.shared.jobs.clone());
        // A thread of its own, because an app may ask its login service over the network here.
        let started = std::thread::Builder::new().name("dwell-login".into()).spawn(move || {
            let start = Instant::now();
            let says = catch_unwind(AssertUnwindSafe(|| ask(fresh))).unwrap_or(Login::Unknown);
            let says = if start.elapsed() < TIMEOUT { says } else { Login::Unknown };
            let _ = jobs.send(Box::new(move |core| { core.login.running = false; core.signed_in(says, fresh) }));
        });
        if started.is_err() { self.login.running = false }
        None
    }

    /// The token of the present person was too old when it arrived.
    pub fn needs_token(&self) -> bool { self.state.links.iter().any(|l| l.stale && l.visitor == self.state.visitor) }

    pub fn login_changed(&mut self) { self.login.wanted = true }

    /// The app, or a page of it, says it without being asked.
    pub fn login_says(&mut self, says: Login) {
        self.login.on = true;
        self.signed_in(says, true);
    }

    /// The cases under `logins` in contract/cases.json.
    pub(crate) fn signed_in(&mut self, says: Login, fresh: bool) {
        if !self.state.analytics { return }
        let says = match says {
            Login::Unknown => return,
            Login::Nobody => None,
            Login::Token(token) => match subject(&token) {
                Some(sub) => Some((token, sub)),
                None => { self.sign_in_problem = Some("the token of the login cannot be read".into()); return }
            },
        };
        let (visitor, refused) = (self.state.visitor, self.state.refused.as_ref());
        let link = self.state.links.iter_mut().find(|l| l.visitor == visitor);
        let before = link.as_ref().map(|l| &l.sub).or(self.state.person.as_ref());
        let Some((token, sub)) = says else {
            // Also after a refused sign-in: what that person did must not go to the next one.
            if before.is_some() || refused.is_some() { self.new_visitor() }
            return;
        };
        if before == Some(&sub) {
            // The token of a question for a saved one may be the one that just was too old. The fresh one is asked next.
            if let Some(link) = link && link.stale && fresh { (link.token, link.stale) = (token, false); self.dirty = true }
            return;
        }
        match refused {
            Some(r) if before.is_none() && r.sub == sub => if r.deleted || !self.login.retry { return },
            None if before.is_none() => {}
            _ => self.new_visitor(),
        }
        self.link(token, sub);
    }
}
