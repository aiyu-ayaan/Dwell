//! Every library runs the cases in contract/cases.json. Answers come over a real connection.
use super::fake::{App, START, token};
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

/// Fields with so many levels, the group of fields being the first.
fn nested(levels: u64) -> Props { crate::props! { "p" => (1..levels).fold(json!(1), |v, i| if i % 2 == 0 { json!([v]) } else { json!({ "p": v }) }) } }

fn says(case: &Value, a: &Asked) -> String {
    if case["status"] == 0 { return String::new() }
    let mut body = case["body"].as_str().unwrap().to_string();
    for (name, value) in [("$batch", &a.body["batch"]), ("$event", &a.body["events"][1]["event_id"]), ("$visitor", &a.body["visitor"]), ("$id", &a.body["id"]), ("$install", &a.body["install"])] {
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

/// The same app at its next start, with the values of an earlier answer.
fn with_values(mut app: App, values: &Value, etag: &str) -> App {
    app.core.state.controls = crate::controls::Saved { values: values.as_object().unwrap().clone(), etag: Some(etag.into()), at: Some(START) };
    app.core.save();
    app.again(START)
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
            // Without a login to ask, too old is refused.
            "fresh" | "drop" => assert!(app.core.state.links.is_empty() && app.core.state.person.is_none() && app.status().problem.is_some() && app.asks().is_none(), "{case}"),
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
fn a_login_is_asked_once_for_a_fresh_token() {
    for case in cases("identify_answers").into_iter().filter(|c| ["fresh", "drop"].contains(&c["do"].as_str().unwrap())) {
        let (mut app, _server) = app(&case);
        app.core.login_says(crate::Login::Token(token("7")));
        one(&mut app);
        assert_eq!(app.status().needs_token, case["do"] == "fresh", "{case}");
        assert_eq!(app.asks(), None, "{case}");
        app.core.login_says(crate::Login::Token(token("7")));
        if case["do"] == "fresh" { one(&mut app) }
        assert!(app.asks().is_none() && !app.status().needs_token && app.status().problem.is_some(), "{case}");
        app.core.login_says(crate::Login::Token(token("7")));
        assert_eq!(app.asks(), None, "not the same person again: {case}");
        // The next start may try once more, but not for somebody who was deleted.
        let mut app = app.again(START + 1000);
        app.core.login_says(crate::Login::Token(token("7")));
        assert_eq!(app.asks().is_some(), !case["body"].as_str().unwrap().contains("deleted"), "{case}");
    }
}

#[test]
fn what_a_login_says() {
    for case in cases("logins") {
        let mut app = App::new("logins");
        app.consent(true);
        for (person, answer) in [("before", super::fake::says(200, "")), ("refused", super::fake::says(403, "{}"))] {
            let Some(sub) = case[person].as_str() else { continue };
            app.core.login_says(crate::Login::Token(token(sub)));
            let (_, body) = app.asks().unwrap();
            app.gets(if person == "before" { super::fake::says(200, json!({ "visitor": body["visitor"] })) } else { answer });
        }
        let visitor = app.core.state.visitor;
        let says = match case["says"].as_str().unwrap() {
            "nobody" => crate::Login::Nobody,
            "unknown" => crate::Login::Unknown,
            "not a token" => crate::Login::Token("not a token".into()),
            sub => crate::Login::Token(token(sub)),
        };
        app.core.login_says(says);
        let did = (app.core.state.visitor != visitor, app.asks().map(|(path, body)| (path, body["visitor"].clone())));
        let link = Some(("/v1/identify".to_string(), json!(app.core.state.visitor)));
        assert_eq!(did, match case["do"].as_str().unwrap() { "nothing" => (false, None), "link" => (false, link), "new_visitor" => (true, None), _ => (true, link) }, "{case}");
    }
}

#[test]
fn answers_to_a_choice() {
    for case in cases("consent_answers") {
        let (mut app, _server) = app(&case);
        app.core.choose(app.at(), true);
        app.track("a");
        one(&mut app);
        let left = app.core.state.choice.is_some();
        match case["do"].as_str().unwrap() {
            "delete" => {
                let no = case["refused"].as_array().unwrap().contains(&json!("analytics"));
                assert_eq!((left, app.status().problem.clone(), app.status().consent, app.status().refused_elsewhere, app.names().is_empty()), (false, None, !no, no, no), "{case}");
            }
            "drop" => assert!(!left && app.status().problem.is_some() && app.status().consent, "{case}"),
            _ => { check_wait(&mut app, &case, one); assert!(left && app.status().consent, "{case}") }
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
fn answers_to_a_question_for_controls() {
    for case in cases("config_answers") {
        let (app, _server) = app(&case);
        let mut app = with_values(app, &json!({ "a": 1 }), "\"old\"");
        (app.core.asking.missing, app.core.asking.asked) = (true, None);
        one(&mut app);
        let saved = &app.core.state.controls;
        match case["do"].as_str().unwrap() {
            "save" => {
                assert_eq!((json!(saved.values), json!(saved.etag)), (case["values"].clone(), case["etag"].clone()), "{case}");
                assert_eq!(app.config().whole_number("a", 0), 1, "they count at the next start");
                assert!(app.config().info().waiting && app.config().apply() && !app.config().info().waiting);
                assert_eq!(json!(app.config().all()), case["values"]);
            }
            what => {
                assert_eq!((json!(saved.values), saved.etag.as_deref()), (json!({ "a": 1 }), Some("\"old\"")), "{case}");
                if what == "keep" { assert_eq!((app.waits(), app.config().info().problem), (None, None)); continue }
                assert!(app.config().info().problem.is_some());
                let (from, to) = if what == "wait" { let s = case["seconds"].as_f64().unwrap(); (s, s * 1.5) } else { (5.0, 10.0) };
                // Never sooner than 10 seconds after the last question.
                assert_eq!(app.waits(), Some(from.max(10.0)), "{case}");
                *app.world.random.lock().unwrap() = 1.0;
                app.pass(from.max(10.0));
                app.core.asking.pace.ok();
                one(&mut app);
                assert_eq!(app.waits(), Some(to.max(10.0)), "{case}");
            }
        }
    }
}

#[test]
fn reads_of_controls() {
    let all: Value = serde_json::from_str(include_str!("../../../../contract/cases.json")).unwrap();
    let app = with_values(App::new("reads"), &all["config_reads"]["values"], "\"x\"");
    for read in all["config_reads"]["reads"].as_array().unwrap() {
        let (key, default, c) = (read["key"].as_str().unwrap(), &read["default"], app.config());
        let (got, unset) = match read["as"].as_str().unwrap() {
            "bool" => (json!(c.bool(key, default.as_bool())), json!(c.bool(key, None))),
            "text" => (json!(c.text(key, default.as_str())), json!(c.text(key, None))),
            "number" => (json!(c.number(key, default.as_f64())), json!(c.number(key, None))),
            "whole_number" => (json!(c.whole_number(key, default.as_i64())), json!(c.whole_number(key, None))),
            _ => (c.json(key, default.clone()), c.json(key, None)),
        };
        // 20 and 20.0 are the same number.
        let same = |a: &Value, b: &Value| a == b || a.as_f64().is_some() && a.as_f64() == b.as_f64();
        assert!(same(&got, &read["gives"]), "{read} gave {got}");
        assert!(got == unset || same(&got, default), "{read}");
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
            _ if case["prop_nested"].is_u64() => nested(case["prop_nested"].as_u64().unwrap()),
            _ => Props::new(),
        };
        let before = (app.status().waiting, app.status().dropped.invalid);
        app.track_with(&text(&case, "name"), props);
        let good = case["good"].as_bool().unwrap();
        assert_eq!((app.status().waiting - before.0, app.status().dropped.invalid - before.1), (usize::from(good), u64::from(!good)), "{case}");
    }
}

#[test]
fn deep_fields_are_not_valid_and_do_not_end_the_app() {
    let mut app = App::new("deep");
    app.consent(true);
    for (levels, good) in [(20, 1), (21, 0), (126, 0), (130, 0)] {
        let before = app.status().dropped.invalid;
        app.track_with("a", nested(levels));
        assert_eq!(app.status().dropped.invalid - before, 1 - good, "{levels}");
    }
    app.track_with("a", crate::props! { "p" => (0..300_000).fold(Value::Null, |v, _| Value::Array(vec![v])) });
    app.core.set_details(crate::props! { "p" => (0..300_000).fold(Value::Null, |v, _| Value::Array(vec![v])) });
    let far = (0..300_000).fold(json!([]), |v, _| Value::Array(vec![v]));
    assert!(app.dwell.call("track", far).is_err());
    assert_eq!((app.names().len(), app.again(START).names().len()), (2, 2));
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
