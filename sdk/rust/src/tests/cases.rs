//! Every library runs the cases in contract/cases.json. Answers come over a real connection.
use super::fake::{App, START};
use super::folder;
use super::server::{Asked, Server, answer};
use crate::core::Next;
use crate::world::World;
use crate::{Config, Props};
use dwell_contract::FeedbackKind;
use serde_json::{Value, json};

fn cases(group: &str) -> Vec<Value> {
    let all: Value = serde_json::from_str(include_str!("../../../../contract/cases.json")).unwrap();
    all[group].as_array().unwrap().clone()
}

/// A text, or one that the case describes as a sign and how often.
fn text(case: &Value, field: &str) -> String {
    match &case[format!("{field}_repeat")] {
        Value::Null => case[field].as_str().unwrap_or("").into(),
        r => r[0].as_str().unwrap().repeat(r[1].as_u64().unwrap() as usize),
    }
}

fn says(case: &Value, a: &Asked) -> String {
    if case["status"] == 0 { return String::new() }
    let mut body = case["body"].as_str().unwrap().to_string();
    for (name, value) in [("$batch", &a.body["batch"]), ("$event", &a.body["events"][1]["event_id"]), ("$visitor", &a.body["visitor"]), ("$id", &a.body["id"])] {
        body = body.replace(name, value.as_str().unwrap_or(""));
    }
    let headers: String = case["headers"].as_object().into_iter().flatten().map(|(k, v)| format!("{k}: {}\r\n", v.as_str().unwrap())).collect();
    answer(case["status"].as_u64().unwrap() as u16, &headers, &body)
}

/// An app that agreed, in front of a server that gives the answer of this case.
fn app(case: &Value) -> (App, Server) {
    let given = case.clone();
    let server = Server::start(move |a| says(&given, a));
    let mut app = App::start(Config::new(&server.url, "app_x", "1.0", folder("case")), START);
    app.consent(true);
    (app, server)
}

fn one(app: &mut App) {
    let Next::Send(r) = app.core.next() else { panic!("nothing to send") };
    let a = app.world.send(&r);
    app.gets(a);
}

/// The wait is right at both ends of chance. `one` was already called with the lower end.
fn check_wait(app: &mut App, case: &Value, again: impl Fn(&mut App)) {
    let (from, to) = match case["do"].as_str().unwrap() { "wait" => { let s = case["seconds"].as_f64().unwrap(); (s, s * 1.5) } _ => (5.0, 10.0) };
    assert_eq!(app.waits(), Some(from), "{case}");
    assert!(app.status().problem.is_some(), "{case}");
    *app.world.random.lock().unwrap() = 1.0;
    app.core.pace.ok();
    again(app);
    assert_eq!(app.waits(), Some(to), "{case}");
}

#[test]
fn answers_to_a_batch() {
    for case in cases("batch_answers") {
        let (mut app, server) = app(&case);
        app.track("a");
        app.core.flush();
        one(&mut app);
        match case["do"].as_str().unwrap() {
            "delete" => {
                let lost: Vec<_> = app.core.queue.iter().map(|w| w.event.props["refused"].as_u64().unwrap()).collect();
                assert_eq!(lost.iter().sum::<u64>(), case["dropped"].as_u64().unwrap(), "{case}");
                assert!(app.status().problem.is_none());
            }
            "split" => {
                assert_eq!(app.names(), ["app_opened", "a"]);
                one(&mut app);
                assert_eq!(server.asked.lock().unwrap()[1].body["events"].as_array().unwrap().len(), 1);
                assert_eq!(app.waits(), Some(5.0), "one event cannot be split");
            }
            _ => { check_wait(&mut app, &case, one); assert_eq!(app.names(), ["app_opened", "a"], "{case}") }
        }
    }
}

#[test]
fn answers_to_a_sign_in() {
    for case in cases("identify_answers") {
        let (mut app, _server) = app(&case);
        let visitor = app.core.state.visitor;
        app.identify("7");
        one(&mut app);
        match case["do"].as_str().unwrap() {
            "delete" => assert_eq!((app.core.state.person.as_deref(), app.core.state.links.len()), (Some("7"), 0), "{case}"),
            "drop" => assert!(app.core.state.links.is_empty() && app.core.state.person.is_none() && app.status().problem.is_some() && app.asks().is_none(), "{case}"),
            "new_visitor" => {
                assert_ne!(app.core.state.visitor, visitor);
                assert_eq!(app.core.state.links[0].visitor, app.core.state.visitor);
                one(&mut app);
                assert!(app.core.state.links.is_empty() && app.asks().is_none(), "a second 409 ends it");
            }
            _ => { check_wait(&mut app, &case, one); assert_eq!(app.core.state.links.len(), 1, "{case}") }
        }
    }
}

#[test]
fn answers_to_feedback() {
    for case in cases("feedback_answers") {
        let (mut app, _server) = app(&case);
        app.consent(false); // not needed for feedback
        app.feedback(FeedbackKind::Idea, None, "Dark mode");
        one(&mut app);
        let left = app.status().messages;
        match case["do"].as_str().unwrap() {
            "delete" => assert_eq!((left, app.status().problem), (0, None), "{case}"),
            "drop" => assert!(left == 0 && app.status().problem.is_some() && app.asks().is_none(), "{case}"),
            _ => { check_wait(&mut app, &case, one); assert_eq!(left, 1, "{case}") }
        }
    }
}

#[test]
fn feedback_that_is_kept() {
    let mut app = App::new("feedback");
    for case in cases("feedback") {
        let kind = serde_json::from_value(case["kind"].clone()).unwrap();
        let before = app.status().messages;
        let good = app.feedback(kind, case["score"].as_i64().map(|s| s as i16), &text(&case, "message"));
        assert_eq!((json!(good), app.status().messages - before), (case["good"].clone(), usize::from(good)), "{case}");
    }
}

#[test]
fn events_that_are_kept() {
    let mut app = App::new("kept");
    app.consent(true);
    app.track("first");
    for case in cases("events") {
        let props = match (&case["props"], &case["prop_repeat"]) {
            (Value::Object(p), _) => p.clone(),
            (_, Value::Array(_)) => crate::props! { "x" => text(&case, "prop") },
            _ => Props::new(),
        };
        let before = (app.status().waiting, app.status().dropped.invalid);
        app.track_with(&text(&case, "name"), props);
        let good = case["good"].as_bool().unwrap();
        assert_eq!((app.status().waiting - before.0, app.status().dropped.invalid - before.1), (usize::from(good), u64::from(!good)), "{case}");
    }
}

#[test]
fn waits_after_failures() {
    for case in cases("waits") {
        for (random, end) in [(0.0, "from"), (1.0, "to")] {
            let mut pace = crate::answer::Pace::default();
            for _ in 0..case["failures"].as_u64().unwrap() { pace.back_off(0, random) }
            assert_eq!(pace.until(0), Some(case[end].as_i64().unwrap() * 1000), "{case}");
        }
    }
}
