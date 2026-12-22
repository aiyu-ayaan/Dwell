//! Who uses the app: a random visitor, and the link to the person who signed in.
use crate::answer::{self, Do};
use crate::core::Core;
use crate::world::{Answer, At};
use base64::Engine;
use base64::prelude::BASE64_URL_SAFE_NO_PAD;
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
}

/// The company's ID of the person. The signature is checked by the server.
fn subject(token: &str) -> Option<String> {
    let claims = BASE64_URL_SAFE_NO_PAD.decode(token.split('.').nth(1)?).ok()?;
    let claims: serde_json::Value = serde_json::from_slice(&claims).ok()?;
    claims["sub"].as_str().filter(|s| !s.trim().is_empty()).map(String::from)
}

impl Core {
    pub fn identify(&mut self, token: String) {
        if !self.state.analytics { return }
        let Some(sub) = subject(&token) else { self.sign_in_problem = Some("the sign-in token cannot be read".into()); return };
        // A link that still waits says who the visitor is just as well.
        let waiting = self.state.links.iter().find(|l| l.visitor == self.state.visitor).map(|l| &l.sub);
        match waiting.or(self.state.person.as_ref()) {
            Some(known) if *known != sub => self.new_visitor(),
            Some(_) if waiting.is_none() => return,
            _ => {}
        }
        self.dirty = true;
        self.sign_in_problem = None;
        let visitor = self.state.visitor;
        // The new token may still be valid when the old one is not.
        match self.state.links.iter_mut().find(|l| l.visitor == visitor) {
            Some(link) => link.token = token,
            None => self.state.links.push(Link { visitor, token, sub, again: false }),
        }
    }

    /// Events that wait stay with the visitor they belong to.
    pub fn new_visitor(&mut self) {
        self.leave_when_due(self.world.at().forward);
        self.state.visitor = Uuid::new_v4();
        self.state.session = None;
        self.state.person = None;
        self.sign_in_problem = None;
        self.dirty = true;
    }

    pub fn link_answered(&mut self, at: At, a: &Answer, visitor: Uuid, token: &str) {
        // Gone when consent was taken back meanwhile.
        let Some(i) = self.state.links.iter().position(|l| l.visitor == visitor) else { return };
        let current = visitor == self.state.visitor;
        match answer::link(a, visitor) {
            Do::Done(()) => {
                let link = self.state.links.remove(i);
                if current { self.state.person = Some(link.sub) }
                self.arrived(at);
            }
            // A newer token came while this one was on its way.
            Do::Drop if self.state.links[i].token != token => {}
            Do::Drop => {
                self.state.links.remove(i);
                self.dirty = true;
                self.sign_in_problem = Some(if a.status == 403 { "the sign-in token was refused, a new one is needed" } else { "the sign-in was refused and will not be sent again" }.into());
            }
            Do::NewVisitor if current && !self.state.links[i].again => {
                self.new_visitor();
                let link = &mut self.state.links[i];
                (link.visitor, link.again) = (self.state.visitor, true);
            }
            Do::NewVisitor => {
                self.state.links.remove(i);
                self.dirty = true;
                self.sign_in_problem = Some("the sign-in belongs to somebody else and will not be sent again".into());
            }
            other => self.hold(at, &other, a),
        }
    }
}
