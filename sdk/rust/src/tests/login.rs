//! The login of the app, and choices about consent that travel.
use super::fake::{App, START, says, token};
use super::server::{Asked, Server, answer, good};
use crate::{Config, Dwell, Login};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex, atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst}};
use std::time::{Duration, Instant};

fn linked(app: &mut App, sub: &str) {
    app.core.login_says(Login::Token(token(sub)));
    let (path, body) = app.asks().unwrap();
    assert_eq!(path, "/v1/identify");
    app.gets(says(200, json!({ "visitor": body["visitor"] })));
}
fn choice(app: &mut App) -> Value {
    let (path, body) = app.asks().unwrap();
    assert_eq!(path, "/v1/consent");
    body
}
fn saved(app: &App, refused: &[&str]) -> crate::world::Answer { says(200, json!({ "install": app.core.state.install, "refused_purposes": refused })) }

#[test]
fn one_person_on_two_devices_without_identify_or_reset() {
    let server = Server::start(good);
    let who = Arc::new(Mutex::new(Login::Nobody));
    let devices: Vec<Dwell> = (0..2).map(|_| {
        let who = who.clone();
        let dwell = Dwell::start(Config::new(&server.url, "app_x", "1.0", super::folder("device")).login(move |_| who.lock().unwrap().clone()));
        dwell.set_consent(true);
        dwell
    }).collect();
    let links = || server.asked.lock().unwrap().iter().filter(|a| a.path == "/v1/identify").map(|a| (a.body["install"].clone(), a.body["visitor"].clone())).collect::<Vec<_>>();
    let mut before = Vec::new();
    for (round, person) in ["anna", "ben"].into_iter().enumerate() {
        let part = |says: Login, name: &str| { *who.lock().unwrap() = says; for d in &devices { d.login_changed(); d.track(name, crate::Props::new()); } };
        part(Login::Token(token(person)), "in");
        let start = Instant::now();
        while links().len() < 2 * round + 2 { assert!(start.elapsed().as_secs() < 10); std::thread::sleep(Duration::from_millis(2)); }
        let new = links().split_off(2 * round);
        assert_ne!(new[0].0, new[1].0, "two installs");
        assert!(new.iter().all(|l| !before.contains(l)), "a new visitor for the next person");
        before = new;
        part(Login::Nobody, "out");
    }
    for d in &devices { d.close(Duration::from_secs(5)); assert_eq!(d.status().problem, None); }
    assert_eq!(links().len(), 4);
}

#[test]
fn the_login_is_asked_at_the_right_times() {
    let asked = Arc::new(Mutex::new(Vec::new()));
    let (list, unknown) = (asked.clone(), Arc::new(AtomicBool::new(false)));
    let off = unknown.clone();
    let mut app = App::start(Config::new("http://localhost:1", "app_x", "1.0", super::folder("asked")).login(move |fresh| { list.lock().unwrap().push(fresh); if off.load(SeqCst) { panic!("offline") } Login::Token(token("7")) }).controls(crate::ControlSettings { refresh_seconds: 86_400, ..Default::default() }), START);
    let count = || asked.lock().unwrap().len();
    app.asks();
    app.in_use(true);
    app.asks();
    assert_eq!(count(), 0, "never without consent");
    app.consent(true);
    app.asks();
    app.login();
    assert_eq!(app.asks().unwrap().0, "/v1/identify");
    app.gets(says(403, json!({ "error": "expired" })));
    app.asks();
    app.login();
    assert_eq!(*asked.lock().unwrap(), [false, true], "a fresh token");
    let (_, body) = app.asks().unwrap();
    app.gets(says(200, json!({ "visitor": body["visitor"] })));
    app.pass(299.0);
    app.asks();
    assert_eq!(count(), 2);
    unknown.store(true, SeqCst);
    app.pass(2.0);
    app.asks();
    app.login();
    assert_eq!((count(), app.core.state.person.as_deref()), (3, Some("7")), "an error signs nobody out");
    app.dwell.login_changed();
    app.work();
    app.asks();
    app.login();
    assert_eq!(count(), 4);
    app.dwell.identify(token("8"));
    app.dwell.reset();
    app.work();
    assert!(app.core.state.person.as_deref() == Some("7") && app.status().problem.is_some(), "the login decides");
    let text = format!("{:?} {:?}", app.status(), Login::Token(token("7")));
    assert!(!text.contains("e30."), "{text}");
}

#[test]
fn a_login_that_hangs_holds_nothing_up() {
    let server = Server::start(good);
    let asked = Arc::new(AtomicUsize::new(0));
    let n = asked.clone();
    let dwell = Dwell::start(Config::new(&server.url, "app_x", "1.0", super::folder("hangs")).login(move |_| { n.fetch_add(1, SeqCst); loop { std::thread::park() } }));
    dwell.set_consent(true);
    dwell.track("a", crate::Props::new());
    dwell.login_changed();
    dwell.close(Duration::from_secs(5));
    assert!(server.paths().contains(&"/v1/batch".into()) && server.paths().contains(&"/v1/consent".into()));
    assert!(asked.load(SeqCst) <= 1, "one question at a time");
}

#[test]
fn a_choice_is_sent_once_first_and_also_after_a_no() {
    let mut app = App::new("choice");
    app.dwell.set_consent(true);
    app.work();
    let body = choice(&mut app);
    assert_eq!((&body["choices"][0]["agreed"], &body["visitor"], &body["choices"][0]["at"]), (&json!(true), &Value::Null, &json!(START)));
    app.gets(says(500, ""));
    // Another answer replaces the one that waits, and a restart keeps it.
    app.pass(60.0);
    app.dwell.set_consent(false);
    app.work();
    let mut app = app.again(START + 90_000);
    let body = choice(&mut app);
    assert_eq!((&body["choices"], &body["sent_at"]), (&json!([{ "purpose": "analytics", "agreed": false, "at": START + 60_000 }]), &json!(START + 90_000)));
    app.gets(saved(&app, &["analytics"]));
    assert!(app.asks().is_none() && !app.status().refused_elsewhere);
    app.dwell.set_consent(false);
    app.work();
    assert_eq!(app.asks(), None, "the server has it");
    // A choice during the answer to the one before.
    app.dwell.set_consent(true);
    app.work();
    choice(&mut app);
    app.dwell.set_consent(false);
    app.work();
    app.gets(saved(&app, &[]));
    assert_eq!(choice(&mut app)["choices"][0]["agreed"], json!(false));
}

#[test]
fn a_choice_names_only_a_visitor_the_server_knows() {
    let mut app = App::new("names");
    app.consent(true);
    app.core.login_says(Login::Token(token("7")));
    app.dwell.set_consent(false);
    app.work();
    assert_eq!(choice(&mut app)["visitor"], Value::Null, "the link still waited");
    app.gets(saved(&app, &["analytics"]));
    app.consent(true);
    linked(&mut app, "7");
    let visitor = app.core.state.visitor;
    app.dwell.set_consent(false);
    app.core.new_visitor();
    app.work();
    // The job of the no runs after the change here, so it belongs to nobody.
    assert_eq!(choice(&mut app)["visitor"], Value::Null);
    app.gets(saved(&app, &["analytics"]));
    app.consent(true);
    linked(&mut app, "7");
    app.dwell.set_consent(false);
    app.work();
    let said = choice(&mut app)["visitor"].clone();
    assert!(said == json!(app.core.state.visitor) && said != json!(visitor));
}

#[test]
fn a_no_from_elsewhere_counts_until_a_yes_here_or_another_person() {
    let how: [fn(&mut App); 2] = [
        |app| { // in the receipt of a batch
            linked(app, "7");
            app.track("a");
            app.core.flush();
            let (_, body) = app.asks().unwrap();
            app.track("b");
            app.gets(says(200, json!({ "batch": body["batch"], "accepted": 2, "refused_visitors": [body["events"][0]["visitor"]] })));
        },
        |app| { // in the answer to a sign-in
            app.track("a");
            app.core.login_says(Login::Token(token("7")));
            let (_, body) = app.asks().unwrap();
            app.gets(says(200, json!({ "visitor": body["visitor"], "refused_purposes": ["analytics"] })));
        },
    ];
    for no in how {
        for yes_here in [true, false] {
            let mut app = App::new("elsewhere");
            app.consent(true);
            app.in_use(true);
            no(&mut app);
            let s = app.status();
            assert!(!s.consent && s.refused_elsewhere && s.waiting == 0, "{s:?}");
            app.track("c");
            assert_eq!((app.names().len(), app.asks()), (0, None), "it is not sent, because nobody said it here");
            let mut app = app.again(START + 1000);
            app.in_use(true);
            app.track("d");
            assert!(app.names().is_empty() && app.status().refused_elsewhere, "it is remembered");
            if yes_here {
                app.dwell.set_consent(true);
                app.work();
                let body = choice(&mut app);
                assert_eq!((&body["visitor"], &body["choices"][0]["agreed"]), (&json!(app.core.state.visitor), &json!(true)));
                app.gets(saved(&app, &[]));
            } else {
                app.core.login_says(Login::Token(token("7")));
                assert!(app.status().refused_elsewhere && app.asks().is_none(), "still the same person");
                app.core.login_says(Login::Nobody);
                app.core.settle();
            }
            assert!(app.status().consent && !app.status().refused_elsewhere);
            assert_eq!(app.names(), ["app_opened"]);
        }
    }
}

#[test]
fn a_no_for_an_earlier_visitor_changes_nothing() {
    let mut app = App::new("earlier");
    app.consent(true);
    linked(&mut app, "7");
    app.track("a");
    app.core.login_says(Login::Nobody);
    app.track("b");
    app.core.flush();
    let (_, body) = app.asks().unwrap();
    app.gets(says(200, json!({ "batch": body["batch"], "accepted": 4, "refused_visitors": [body["events"][0]["visitor"]], "deleted_visitors": [body["events"][0]["visitor"]] })));
    assert!(app.status().consent && app.core.state.refused.is_none());
}

#[test]
fn a_deleted_person_does_not_come_back_by_themselves() {
    let mut app = App::new("deleted");
    app.consent(true);
    linked(&mut app, "7");
    let visitor = app.core.state.visitor;
    app.track("a");
    app.core.flush();
    let (_, body) = app.asks().unwrap();
    app.gets(says(200, json!({ "batch": body["batch"], "accepted": 0, "refused": [body["events"][0]["event_id"], body["events"][1]["event_id"]], "deleted_visitors": [visitor] })));
    assert_ne!(app.core.state.visitor, visitor);
    let mut app = app.again(START + 1000);
    app.core.login_says(Login::Token(token("7")));
    assert_eq!(app.asks(), None, "the device was only still signed in");
    app.core.login_says(Login::Nobody);
    app.core.login_says(Login::Token(token("7")));
    assert_eq!(app.asks().unwrap().0, "/v1/identify", "signed up again");
}

#[test]
fn a_state_from_before_opens_and_its_next_answer_is_sent() {
    let mut app = App::new("old");
    app.consent(true);
    app.identify("7");
    app.track("a");
    let path = app.folder().join("state.json");
    let mut old: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    for new in ["elsewhere", "said", "choice", "refused"] { assert!(old.as_object_mut().unwrap().remove(new).is_some(), "{new}"); }
    for new in ["tried", "stale"] { assert!(old["links"][0].as_object_mut().unwrap().remove(new).is_some(), "{new}"); }
    let (config, visitor) = (app.core.config.clone(), app.core.state.visitor);
    drop(app);
    std::fs::write(&path, old.to_string()).unwrap();
    let mut app = App::start(config, START + 1000);
    assert_eq!((app.core.state.visitor, app.names().len(), app.status().consent), (visitor, 2, true));
    assert_eq!(app.asks().unwrap().0, "/v1/identify", "nothing is made up about when somebody agreed");
    app.gets(says(200, json!({ "visitor": visitor })));
    app.dwell.set_consent(true);
    app.work();
    choice(&mut app);
}

#[test]
fn a_no_that_was_not_noted_for_sending_is_sent_later() {
    let mut app = App::new("noted");
    app.consent(true);
    // Killed right after the file was written.
    crate::state::save_answer(&app.core.disk.refusal, false).unwrap();
    let mut app = app.again(START + 1000);
    assert_eq!(choice(&mut app)["choices"][0]["agreed"], json!(false));
    app.gets(saved(&app, &["analytics"]));
    // Said by another process, which ends before it can send it.
    crate::state::save_answer(&app.core.disk.refusal, true).unwrap();
    assert_eq!(choice(&mut app)["choices"][0]["agreed"], json!(true));
}

#[test]
fn a_page_hands_in_its_login() {
    let refuse = |a: &Asked| if a.path == "/v1/identify" { answer(403, "", "{\"error\":\"expired\"}") } else { good(a) };
    let server = Server::start(refuse);
    let dwell = Dwell::start(Config::new(&server.url, "app_x", "1.0", super::folder("page")));
    dwell.set_consent(true);
    assert_eq!(dwell.call("login", json!([{ "says": "token", "token": token("7") }])), Ok(Value::Null));
    let start = Instant::now();
    while dwell.call("config.snapshot", Value::Null).unwrap()["needsToken"] != json!(true) { assert!(start.elapsed().as_secs() < 10); std::thread::sleep(Duration::from_millis(2)); }
    for says in ["nobody", "unknown"] { assert_eq!(dwell.call("login", json!([{ "says": says }])), Ok(Value::Null)); }
    for wrong in [json!([]), json!(["nobody"]), json!([{ "says": "token" }]), json!([{ "says": "somebody" }])] { assert!(dwell.call("login", wrong).is_err()); }
}

#[test]
fn an_expired_link_sent_before_any_page_spoke_does_not_block_the_fresh_token() {
    let mut app = App::new("expired");
    app.consent(true);
    app.identify("7");
    app.asks().unwrap();
    app.gets(says(403, "{\"error\":\"expired\"}"));
    app.core.login_says(Login::Token(token("7")));
    assert_eq!(app.asks().unwrap().0, "/v1/identify");
}

#[test]
fn a_saved_token_does_not_count_as_the_fresh_one() {
    let mut app = App::new("saved");
    app.consent(true);
    app.core.login_says(Login::Token(token("7")));
    app.asks().unwrap();
    app.gets(says(403, r#"{"error":"expired"}"#));
    // The answer to a question for a saved token, which comes after the 403.
    app.core.signed_in(Login::Token(token("7")), false);
    assert!(app.core.needs_token() && app.asks().is_none(), "the fresh one is asked next");
    app.core.signed_in(Login::Token(token("7")), true);
    assert_eq!(app.asks().unwrap().0, "/v1/identify");
}
