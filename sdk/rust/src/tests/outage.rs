//! Dwell is away, half there, or somebody else answers. Requests go over a real connection, time is set by hand.
use super::fake::{App, START, token};
use super::folder;
use super::server::{Server, answer, good};
use crate::core::Next;
use crate::world::{At, World};
use crate::Config;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

const MINUTE: f64 = 60.0;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Mode { Good, CutAfterSaving, LoginPage, Down, WrongKey, Busy }

/// A Dwell that keeps each event once, by its ID, at the time it finds for it.
struct Dwell { server: Server, mode: Arc<Mutex<Mode>>, now: Arc<Mutex<i64>>, events: Arc<Mutex<HashMap<String, (i64, Value)>>> }

impl Dwell {
    fn start() -> Self {
        let (mode, now, events) = (Arc::new(Mutex::new(Mode::Good)), Arc::new(Mutex::new(START)), Arc::new(Mutex::new(HashMap::new())));
        let (m, n, list) = (mode.clone(), now.clone(), events.clone());
        let server = Server::start(move |a| {
            let mode = *m.lock().unwrap();
            if matches!(mode, Mode::Good | Mode::CutAfterSaving) {
                for e in a.body["events"].as_array().into_iter().flatten() {
                    let ts = *n.lock().unwrap() - (a.body["sent_at"].as_i64().unwrap() - e["ts"].as_i64().unwrap());
                    list.lock().unwrap().entry(e["event_id"].as_str().unwrap().to_string()).or_insert((ts, e.clone()));
                }
            }
            match mode {
                Mode::Good => good(a),
                Mode::CutAfterSaving | Mode::Down => String::new(),
                Mode::LoginPage => answer(200, "", "<html>Please log in</html>"),
                Mode::WrongKey => answer(401, "", ""),
                Mode::Busy => answer(503, "retry-after: 60\r\n", ""),
            }
        });
        Self { server, mode, now, events }
    }

    fn app(&self, name: &str) -> App { App::start(Config::new(&self.server.url, "app_x", "1.0", folder(name)), START) }
    fn set(&self, mode: Mode) { *self.mode.lock().unwrap() = mode }
    fn names(&self) -> Vec<String> {
        let mut all: Vec<_> = self.events.lock().unwrap().values().cloned().collect();
        all.sort_by_key(|(_, e)| e["event_id"].to_string());
        all.into_iter().map(|(_, e)| e["name"].as_str().unwrap().into()).collect()
    }
    fn count(&self, name: &str) -> usize { self.names().iter().filter(|n| *n == name).count() }

    /// Lets time pass and does everything that comes due, at the moment it comes due.
    fn go(&self, app: &mut App, seconds: f64) {
        let end = app.at().forward + (seconds * 1000.0) as i64;
        loop {
            match app.core.next() {
                Next::Send(r) => { let a = app.world.send(&r); app.gets(a) }
                Next::Wait(at) => {
                    let to = at.filter(|t| *t < end).unwrap_or(end);
                    let step = to - app.at().forward;
                    app.pass(step as f64 / 1000.0);
                    *self.now.lock().unwrap() += step;
                    if to == end { return app.core.settle() }
                }
            }
        }
    }
}

#[test]
fn a_bad_day_loses_nothing_and_counts_nothing_twice() {
    let dwell = Dwell::start();
    let mut app = dwell.app("day");
    app.consent(true);
    let mut tracked = 0;
    for mode in [Mode::Down, Mode::CutAfterSaving, Mode::LoginPage, Mode::Busy, Mode::Good, Mode::LoginPage, Mode::CutAfterSaving, Mode::WrongKey] {
        dwell.set(mode);
        for _ in 0..40 { app.track("a"); tracked += 1; dwell.go(&mut app, 20.0); }
        if mode == Mode::LoginPage { let ts = app.at().ts; let (at, old) = (app.at(), app); app = old.again(ts); assert_eq!(app.at().ts, at.ts); }
    }
    assert!(app.status().waiting > 0 && app.status().problem.is_some());
    dwell.set(Mode::Good);
    dwell.go(&mut app, 3600.0);
    assert!(app.status().waiting > 0, "after a refused key it waits a day");
    dwell.go(&mut app, 36.0 * 3600.0);
    assert_eq!((app.status().waiting, app.status().problem.clone(), dwell.count("a"), dwell.count("events_dropped")), (0, None, tracked, 0));
    let sent: usize = dwell.server.asked.lock().unwrap().iter().filter_map(|a| a.body["events"].as_array()).map(Vec::len).sum();
    assert!(sent > dwell.names().len(), "some came twice");
}

#[test]
fn a_full_queue_reports_exactly_what_was_lost() {
    let dwell = Dwell::start();
    let mut config = Config::new(&dwell.server.url, "app_x", "1.0", folder("full"));
    config.max_bytes = 20_000;
    let mut app = App::start(config, START);
    app.consent(true);
    dwell.set(Mode::Down);
    for i in 0..500 {
        app.track("a");
        if i == 300 { app = app.again(START + 1000); }
    }
    for _ in 0..3 { app.track(" "); }
    assert_eq!(app.status().dropped.invalid, 3);
    dwell.set(Mode::Good);
    // The queue goes on losing events while a batch is on its way, also some of that batch, which do arrive.
    app.core.flush();
    let Next::Send(r) = app.core.next() else { panic!() };
    for _ in 0..30 { app.track("a"); }
    let a = app.world.send(&r);
    app.gets(a);
    dwell.go(&mut app, 60.0);
    let lost: Vec<u64> = dwell.events.lock().unwrap().values().filter(|(_, e)| e["name"] == "events_dropped").flat_map(|(_, e)| ["full", "refused", "invalid"].map(|f| e["props"][f].as_u64().unwrap())).collect();
    // 530 of the app, and the first app_opened, which is an event too.
    assert_eq!((lost.len(), lost[0] as usize + dwell.count("a") + dwell.count("app_opened"), &lost[1..]), (3, 531, &[0, 3][..]));
    assert_eq!(app.status().dropped, Default::default());
}

#[test]
fn a_clock_that_was_wrong_for_a_while_gives_right_times() {
    let dwell = Dwell::start();
    let mut app = dwell.app("clock");
    app.consent(true);
    dwell.set(Mode::Down);
    let year = 365 * 86_400_000;
    for (name, change) in [("a", 0), ("b", -year), ("c", year)] {
        app.set_clock(change);
        app.track(name);
        dwell.go(&mut app, 10.0 * MINUTE);
    }
    dwell.set(Mode::Good);
    dwell.go(&mut app, 3600.0);
    let mut times: Vec<_> = dwell.events.lock().unwrap().values().map(|(ts, e)| (ts - START, e["name"].as_str().unwrap().to_string(), e["ts"].as_i64().unwrap() - START)).collect();
    times.sort();
    let m = 60_000;
    assert_eq!(times, [(-1, "app_opened".into(), -1), (0, "a".into(), 0), (10 * m, "b".into(), 10 * m - year), (20 * m, "c".into(), 20 * m)]);
}

#[test]
fn a_broken_state_file_loses_no_events() {
    let dwell = Dwell::start();
    let mut app = dwell.app("broken");
    app.consent(true);
    app.track("a");
    let file = app.folder().join("state.json");
    let (whole, visitor) = (std::fs::read(&file).unwrap(), app.core.state.visitor);
    for cut in (0..whole.len()).step_by(7) {
        app = app.again(START);
        std::fs::write(&file, &whole[..cut]).unwrap();
        app = app.again(START);
        assert_eq!((app.names().len(), app.asks().is_some()), (2, true), "cut at {cut}: kept, and the answer about consent has a file of its own");
    }
    std::fs::write(&file, b"{\"install\":5}").unwrap();
    app = app.again(START);
    app.consent(true);
    dwell.go(&mut app, MINUTE);
    assert_eq!(dwell.names(), ["app_opened", "a"]);
    assert!(dwell.events.lock().unwrap().values().all(|(_, e)| e["visitor"] == json!(visitor)));
}

#[test]
fn consent_taken_back_while_a_batch_is_on_its_way() {
    let dwell = Dwell::start();
    let mut app = dwell.app("withdrawn");
    app.consent(true);
    app.track("a");
    app.identify("7");
    app.core.flush();
    let Next::Send(link) = app.core.next() else { panic!() };
    app.consent(false);
    let a = app.world.send(&link);
    app.gets(a);
    assert_eq!((app.status().waiting, app.status().messages, app.asks()), (0, 0, None));
    app.consent(true);
    app.track("b");
    app.core.identify(token("7"));
    dwell.go(&mut app, MINUTE);
    assert_eq!(dwell.names(), ["app_opened", "b"]);
}

/// Overview and Reports count from exactly these events, sessions and times. The web library has the same day.
#[test]
fn a_known_day_of_use() {
    let dwell = Dwell::start();
    let mut app = dwell.app("known");
    app.consent(true);
    // Reads for 10 minutes, exports, leaves.
    app.in_use(true);
    app.track("document_opened");
    dwell.go(&mut app, 10.0 * MINUTE);
    app.track_with("document_exported", props! { "format" => "pdf" });
    dwell.go(&mut app, 0.5 * MINUTE);
    app.in_use(false);
    // Back after 5 minutes: the same visit.
    dwell.go(&mut app, 5.0 * MINUTE);
    app.in_use(true);
    dwell.go(&mut app, MINUTE);
    app.in_use(false);
    // Back after two hours: a new visit. The app says when nobody has moved for 5 minutes.
    dwell.go(&mut app, 120.0 * MINUTE);
    app.in_use(true);
    dwell.go(&mut app, 5.0 * MINUTE);
    app.in_use(false);
    dwell.go(&mut app, 55.0 * MINUTE);
    // Something in the background, 40 minutes later: a visit of its own, because the app said so.
    dwell.go(&mut app, 40.0 * MINUTE);
    app.track("import_finished");
    dwell.go(&mut app, 60.0 * MINUTE);

    let mut seen: Vec<_> = dwell.events.lock().unwrap().values().cloned().collect();
    seen.sort_by_key(|(ts, e)| (*ts, e["event_id"].to_string()));
    let mut sessions: Vec<Value> = Vec::new();
    let list: Vec<(usize, String, i64)> = seen.iter().map(|(ts, e)| {
        assert_eq!(e["ts"], json!(ts), "the server finds the same time");
        if !sessions.contains(&e["session"]) { sessions.push(e["session"].clone()) }
        (sessions.len(), e["name"].as_str().unwrap().into(), ts - START)
    }).collect();
    let (back, second, third) = (15.5, 136.5, 236.5);
    // Minutes, and the millisecond that keeps two events in order.
    let wanted = [(1, "app_opened", 0.0, 0), (1, "document_opened", 0.0, 1), (1, "app_active", 4.0, 1), (1, "app_active", 8.0, 1), (1, "document_exported", 10.0, 0), (1, "app_closed", 10.5, 0),
        (1, "app_opened", back, 0), (1, "app_closed", back + 1.0, 0),
        (2, "app_opened", second, 0), (2, "app_active", second + 4.0, 0), (2, "app_closed", second + 5.0, 0),
        (3, "app_opened", third, -1), (3, "import_finished", third, 0)];
    assert_eq!(list, wanted.map(|(s, n, minutes, ms)| (s, n.to_string(), (minutes * 60_000.0) as i64 + ms)));
    assert!(seen.iter().all(|(_, e)| e["visitor"] == seen[0].1["visitor"]));
    let At { forward, .. } = app.at();
    assert_eq!((forward - 5) as f64 / 60_000.0, third + 60.0);
}
