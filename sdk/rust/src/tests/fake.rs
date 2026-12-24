//! A world in which the test sets the clock, chance and the answers.
use super::folder;
use crate::core::{Core, Job, Next};
use crate::world::{Answer, At, Real, Request, World};
use crate::{Config, ControlSettings, Dwell, FeedbackKind, Status};
use base64::{Engine, prelude::BASE64_URL_SAFE_NO_PAD};
use serde_json::{Value, json};
use std::path::Path;
use std::sync::{Arc, Mutex, mpsc::Receiver};

pub const START: i64 = 1_790_000_000_000;

pub struct Fake { pub at: Mutex<At>, pub random: Mutex<f64>, real: Real }

impl World for Fake {
    fn at(&self) -> At { *self.at.lock().unwrap() }
    fn random(&self) -> f64 { *self.random.lock().unwrap() }
    fn send(&self, request: &Request) -> Answer { self.real.send(request) }
}

/// One start of an app, driven by hand.
pub struct App { pub core: Core, pub world: Arc<Fake>, jobs: Receiver<Job>, pub dwell: Dwell }

impl App {
    pub fn new(name: &str) -> Self { Self::start(Config::new("http://localhost:1", "app_x", "1.0", folder(name)).controls(ControlSettings { refresh_seconds: 86_400, ..Default::default() }), START) }

    pub fn start(config: Config, ts: i64) -> Self {
        let world = Arc::new(Fake { at: Mutex::new(At { ts, forward: 5 }), random: Mutex::new(0.0), real: Real::new() });
        let (tell, jobs) = std::sync::mpsc::channel();
        let mut core = Core::new(config, world.clone(), tell);
        core.load();
        // Tests that are not about controls start with an answer.
        (core.asking.missing, core.asking.asked) = (false, Some(5));
        let dwell = Dwell::of(&core, world.clone());
        // This thread does the work, so nothing here waits for it.
        let _ = dwell.0.thread.set(std::thread::current().id());
        Self { core, world, jobs, dwell }
    }

    /// Ends this process, without a word, and starts the next one.
    pub fn again(self, ts: i64) -> Self {
        let config = self.core.config.clone();
        drop(self);
        Self::start(config, ts)
    }

    pub fn folder(&self) -> std::path::PathBuf { Path::new(&self.core.config.folder).join("dwell") }
    pub fn at(&self) -> At { self.world.at() }
    /// Time passes, on both clocks.
    pub fn pass(&self, seconds: f64) { let mut at = self.world.at.lock().unwrap(); at.ts += (seconds * 1000.0).round() as i64; at.forward += (seconds * 1000.0).round() as i64; }
    /// Somebody changes the clock of the device.
    pub fn set_clock(&self, by: i64) { self.world.at.lock().unwrap().ts += by }

    pub fn track(&mut self, name: &str) { self.track_with(name, crate::Props::new()) }
    pub fn track_with(&mut self, name: &str, props: crate::Props) {
        self.dwell.track(name, props);
        self.work();
    }
    /// Tests that are not about sending the choice start as if the server had it.
    pub fn consent(&mut self, yes: bool) { self.dwell.set_consent(yes); self.work(); self.core.state.choice = None; self.core.settle() }
    pub fn in_use(&mut self, yes: bool) { self.core.use_changed(self.at(), yes); self.core.settle() }

    pub fn identify(&mut self, sub: &str) { self.core.identify(token(sub)); self.core.settle() }
    pub fn reset(&mut self) { self.core.new_visitor(); self.core.settle() }

    pub fn feedback(&mut self, kind: FeedbackKind, score: Option<i16>, message: &str) -> bool {
        let good = self.dwell.feedback(kind, score, message);
        self.work();
        good
    }

    /// The next request, if one may go now: its path and body.
    pub fn asks(&mut self) -> Option<(String, Value)> {
        let next = self.core.next();
        self.core.settle();
        let Next::Send(r) = next else { return None };
        Some((r.url[r.url.find("/v1/").unwrap()..].into(), serde_json::from_slice(&r.body).unwrap()))
    }
    /// The next request that is not a choice about consent. That one is saved first.
    pub fn asks_more(&mut self) -> Option<(String, Value)> {
        let next = self.asks()?;
        if next.0 != "/v1/consent" { return Some(next) }
        let no = next.1["choices"][0]["agreed"] == false;
        self.gets(says(200, json!({ "install": next.1["install"], "refused_purposes": if no { vec!["analytics"] } else { vec![] } })));
        self.asks()
    }
    pub fn gets(&mut self, answer: Answer) { self.core.answered(answer); self.core.settle() }
    /// Seconds until the library wants to do something by itself.
    pub fn waits(&mut self) -> Option<f64> {
        match self.core.next() { Next::Wait(t) => t.map(|t| (t - self.at().forward) as f64 / 1000.0), Next::Send(r) => panic!("{} was sent", r.url) }
    }
    /// Waits for the login of the app, which has a thread of its own.
    pub fn login(&mut self) { let job = self.jobs.recv_timeout(std::time::Duration::from_secs(5)).unwrap(); job(&mut self.core); self.work() }
    pub fn status(&self) -> Status { self.core.shared.status.lock().unwrap().clone() }

    /// Does what was handed to the thread that a real app has.
    pub fn work(&mut self) { while let Ok(job) = self.jobs.try_recv() { job(&mut self.core) } self.core.settle() }
    pub fn config(&self) -> &crate::Controls { &self.core.shared.controls }

    /// The names that wait, oldest first.
    pub fn names(&self) -> Vec<String> { self.core.queue.iter().map(|w| w.event.name.clone()).collect() }
}

pub fn says(status: u16, body: impl ToString) -> Answer { Answer { status, body: body.to_string().into(), ..Default::default() } }

/// The receipt for what `asks` gave.
pub fn receipt(body: &Value) -> Answer { says(200, json!({ "batch": body["batch"], "accepted": body["events"].as_array().unwrap().len() })) }

pub fn token(sub: &str) -> String { format!("e30.{}.{}", BASE64_URL_SAFE_NO_PAD.encode(json!({ "sub": sub, "exp": 1 }).to_string()), uuid::Uuid::new_v4()) }
