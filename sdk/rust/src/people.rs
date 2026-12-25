//! Who uses the app: a random visitor, and the link to the person who signed in.
use crate::answer::{self, Do};
use crate::core::{Busy, Core, Next};
use crate::world::{Answer, At};
use base64::Engine;
use base64::prelude::BASE64_URL_SAFE_NO_PAD;
use dwell_contract::{Choice, Consent, Purpose};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Waits until the server knows it.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Link {
    pub visitor: Uuid,
    pub token: String,
    pub sub: String,
    /// Sent once more with a new visitor, because the first was somebody else.
    pub again: bool,
    /// The token was too old, and a fresh one was asked for. That happens once.
    #[serde(default)]
    pub tried: bool,
    /// Waits for that fresh one.
    #[serde(default)]
    pub stale: bool,
}

/// Somebody whose sign-in the server does not take.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Refused {
    pub sub: String,
    /// Not sent again at the next start either. Otherwise a deleted person would come back because a device was still signed in.
    pub deleted: bool,
}

/// What somebody allowed or not, until the server has it.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Chosen {
    pub agreed: bool,
    /// The device clock at that moment.
    pub ts: i64,
    #[serde(skip)]
    forward: Option<i64>,
    /// Only when the server knew who this was at that moment.
    visitor: Option<Uuid>,
}

/// The company's ID of the person. The signature is checked by the server.
pub fn subject(token: &str) -> Option<String> {
    let claims = BASE64_URL_SAFE_NO_PAD.decode(token.split('.').nth(1)?).ok()?;
    let claims: serde_json::Value = serde_json::from_slice(&claims).ok()?;
    claims["sub"].as_str().filter(|s| !s.trim().is_empty()).map(String::from)
}

impl Core {
    /// Whether anything may be recorded and sent about this person.
    pub fn allowed(&self) -> bool { self.state.analytics && !self.state.elsewhere }

    pub fn choose(&mut self, at: At, agreed: bool) {
        self.state.said = Some(agreed);
        self.state.choice = Some(Chosen { agreed, ts: at.ts, forward: Some(at.forward), visitor: self.state.person.as_ref().map(|_| self.state.visitor) });
        self.dirty = true;
    }

    pub fn send_choice(&mut self, at: At, c: Chosen) -> Next {
        // The present time on the clock the choice was made with, also when that clock was changed since.
        let sent_at = c.forward.map_or(at.ts, |f| c.ts + at.forward - f);
        let next = self.request("/v1/consent", &Consent { install: self.state.install, visitor: c.visitor, platform: self.config.platform, sent_at, choices: vec![Choice { purpose: Purpose::Analytics, agreed: c.agreed, at: c.ts }] });
        self.busy = Some(Busy::Consent(c));
        next
    }

    pub fn choice_answered(&mut self, at: At, a: &Answer, sent: &Chosen) {
        // Somebody chose again meanwhile. That one comes next, and its answer counts.
        let last = self.state.choice.as_ref() == Some(sent);
        match answer::consent(a, self.state.install) {
            Do::Done(refused) => {
                self.arrived(at);
                if !last { return }
                self.state.choice = None;
                // After a no here it is refused anyway, and that is no news from elsewhere.
                if refused && sent.agreed && sent.visitor.is_none_or(|v| v == self.state.visitor) { self.refuse_elsewhere() }
            }
            Do::Drop => {
                if last { self.state.choice = None; self.dirty = true }
                self.problem = Some("the answer about consent was refused by the server and will not be sent again".into());
            }
            other => self.hold(at, &other, a),
        }
    }

    /// Like a no on this device, but nobody said it here, so it is not sent.
    pub fn refuse_elsewhere(&mut self) {
        if !self.allowed() { return }
        self.state.elsewhere = true;
        self.forget();
    }

    /// The server deleted the person of the present visitor.
    pub fn visitor_deleted(&mut self) {
        let person = self.state.person.take();
        self.new_visitor();
        self.state.refused = person.map(|sub| Refused { sub, deleted: true });
    }

    pub fn identify(&mut self, token: String) {
        if self.login.on { self.login.ignored = true; return }
        if !self.state.analytics { return }
        let Some(sub) = subject(&token) else { self.sign_in_problem = Some("the sign-in token cannot be read".into()); return };
        // A link that still waits says who the visitor is just as well.
        let waiting = self.state.links.iter().find(|l| l.visitor == self.state.visitor).map(|l| &l.sub);
        match waiting.or(self.state.person.as_ref()) {
            Some(known) if *known != sub => self.new_visitor(),
            Some(_) if waiting.is_none() => return,
            _ => {}
        }
        self.link(token, sub);
    }

    pub fn reset(&mut self) { if self.login.on { self.login.ignored = true } else { self.new_visitor() } }

    pub fn link(&mut self, token: String, sub: String) {
        if !self.allowed() { return }
        self.dirty = true;
        self.sign_in_problem = None;
        self.state.refused = None;
        let visitor = self.state.visitor;
        // The new token may still be valid when the old one is not.
        match self.state.links.iter_mut().find(|l| l.visitor == visitor) {
            Some(link) => (link.token, link.stale) = (token, false),
            None => self.state.links.push(Link { visitor, token, sub, again: false, tried: false, stale: false }),
        }
    }

    /// Events that wait stay with the visitor they belong to.
    pub fn new_visitor(&mut self) {
        let at = self.world.at();
        self.leave_when_due(at.forward);
        self.state.visitor = Uuid::new_v4();
        self.state.session = None;
        self.state.person = None;
        self.state.refused = None;
        // Nobody can give a fresh token for who left.
        self.state.links.retain(|l| !l.stale);
        self.sign_in_problem = None;
        self.dirty = true;
        // That no was of the person who left.
        if std::mem::take(&mut self.state.elsewhere) { self.resume(at) }
    }

    pub fn link_answered(&mut self, at: At, a: &Answer, visitor: Uuid, token: &str) {
        // Gone when consent was taken back meanwhile.
        let Some(i) = self.state.links.iter().position(|l| l.visitor == visitor) else { return };
        let current = visitor == self.state.visitor;
        match answer::link(a, visitor) {
            Do::Done(refused) => {
                let link = self.state.links.remove(i);
                if current { self.state.person = Some(link.sub) }
                self.arrived(at);
                if current && refused { self.refuse_elsewhere() }
            }
            // A newer token came while this one was on its way.
            Do::Drop | Do::Fresh if self.state.links[i].token != token => {}
            Do::Fresh if current && self.login.on && !self.state.links[i].tried => {
                let link = &mut self.state.links[i];
                (link.tried, link.stale) = (true, true);
                self.dirty = true;
                self.login.wanted = true;
            }
            // Too old, and no login to ask yet: a page behind the bridge may still bring a fresh one.
            Do::Fresh if !self.login.on => {
                let retry = self.login.retry;
                self.drop_link(i, a, "the sign-in token was refused, a new one is needed");
                self.login.retry = retry;
            }
            Do::Drop | Do::Fresh => self.drop_link(i, a, if a.status == 403 { "the sign-in token was refused, a new one is needed" } else { "the sign-in was refused and will not be sent again" }),
            Do::NewVisitor if current && !self.state.links[i].again => {
                // Out of the list, because it goes on with the new visitor.
                let mut link = self.state.links.remove(i);
                self.new_visitor();
                (link.visitor, link.again) = (self.state.visitor, true);
                self.state.links.push(link);
            }
            Do::NewVisitor => self.drop_link(i, a, "the sign-in belongs to somebody else and will not be sent again"),
            other => self.hold(at, &other, a),
        }
    }

    fn drop_link(&mut self, i: usize, a: &Answer, why: &str) {
        let link = self.state.links.remove(i);
        self.dirty = true;
        self.sign_in_problem = Some(why.into());
        if link.visitor == self.state.visitor {
            self.state.refused = Some(Refused { sub: link.sub, deleted: answer::because(a, "deleted") });
            self.login.retry = false;
        }
    }
}
