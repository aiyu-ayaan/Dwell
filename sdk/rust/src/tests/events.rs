use super::fake::{App, START, receipt, says};
use crate::world::Answer;
use dwell_contract::FeedbackKind;
use serde_json::json;

#[test]
fn nothing_is_kept_before_consent_and_nothing_stays_after_a_no() {
    let mut app = App::new("consent");
    app.in_use(true);
    app.track("early");
    app.track(" ");
    assert_eq!((app.names().len(), app.asks(), app.status().dropped.invalid), (0, None, 0));
    app.consent(true);
    app.track("a");
    assert_eq!(app.names(), ["app_opened", "a"]);
    let mut app = app.again(START + 1000);
    assert!(app.core.state.analytics, "it is remembered");
    app.consent(false);
    app.track("late");
    assert_eq!((app.names().len(), std::fs::metadata(app.folder().join("events")).unwrap().len()), (0, 0));
    app.core.flush();
    assert_eq!(app.asks(), None);
    assert!(!app.again(START + 2000).core.state.analytics);
}

#[test]
fn events_go_after_30_seconds_or_when_20_wait() {
    let mut app = App::new("when");
    app.consent(true);
    app.track_with("a", props! { "format" => "pdf", "pages" => 12 });
    assert_eq!(app.waits(), Some(29.999)); // app_opened came 1 ms before
    app.pass(30.0);
    let (path, body) = app.asks().unwrap();
    assert_eq!((path.as_str(), &body["platform"], &body["sent_at"]), ("/v1/batch", &json!("desktop"), &json!(START + 30_000)));
    let event = &body["events"][1];
    assert_eq!((&event["name"], &event["ts"], &event["version"], &event["props"]), (&json!("a"), &json!(START), &json!("1.0"), &json!({ "format": "pdf", "pages": 12 })));
    for _ in 0..3 { app.track("b"); }
    assert_eq!(app.asks(), None, "one request at a time");
    app.gets(receipt(&body));
    assert_eq!(app.status().last_sent, Some(START + 30_000));
    let (_, body) = app.asks().expect("the rest follows at once");
    app.gets(receipt(&body));
    for i in 0..20 { assert_eq!(app.asks(), None, "{i} wait"); app.track("c"); }
    assert!(app.asks().is_some());
}

#[test]
fn a_session_ends_after_30_minutes_also_across_a_restart() {
    let mut app = App::new("session");
    app.consent(true);
    app.track("a");
    app.pass(29.0 * 60.0);
    app.set_clock(-86_400_000); // the clock of the device does not matter while the app runs
    app.track("b");
    app.pass(30.0 * 60.0);
    app.track("c");
    let ts = app.at().ts;
    let mut app = app.again(ts + 60_000);
    app.track("d");
    let mut app = app.again(ts + 60_000 + 30 * 60_000);
    app.track("e");
    assert_eq!(app.names(), ["app_opened", "a", "b", "app_opened", "c", "d", "app_opened", "e"]);
    let mut sessions: Vec<_> = app.core.queue.iter().map(|w| w.event.session).collect();
    sessions.dedup();
    assert_eq!(sessions.len(), 3);
}

#[test]
fn a_session_goes_on_after_a_restart_when_its_events_are_sent() {
    let mut app = App::new("sent");
    app.consent(true);
    app.track("a");
    app.core.flush();
    let (_, body) = app.asks().unwrap();
    app.core.answered(receipt(&body)); // and the process dies here
    let mut app = app.again(START + 60_000);
    app.track("b");
    assert_eq!(app.names(), ["b"]);
}

#[test]
fn a_sign_of_life_only_while_in_use_and_quiet() {
    let mut app = App::new("active");
    app.consent(true);
    app.in_use(true);
    app.pass(200.0);
    app.track("a");
    let (_, body) = app.asks().unwrap();
    app.gets(receipt(&body));
    assert_eq!(app.waits(), Some(240.0));
    app.pass(240.0);
    app.waits();
    assert_eq!(app.names(), ["app_active"]);
    app.in_use(false);
    app.in_use(false);
    app.pass(1.0);
    let (_, body) = app.asks().expect("leaving the front sends");
    app.gets(receipt(&body));
    app.pass(3600.0);
    assert_eq!((app.waits(), app.names().len()), (None, 0), "nothing by itself in the background");
    app.in_use(true);
    assert_eq!(app.names(), ["app_opened"]);
    app.pass(8.0 * 3600.0); // the laptop slept
    app.asks();
    assert_eq!(app.names(), ["app_opened", "app_opened"]);
    app.pass(8.0 * 3600.0);
    app.in_use(false);
    assert_eq!(app.names().len(), 2, "closing after hours is no visit");
}

#[test]
fn only_the_end_of_a_wait_the_server_asked_for_ends_it() {
    for (after, seconds) in [("60", 60.0), ("0", 1.0)] {
        let mut app = App::new("wait");
        app.consent(true);
        app.track("a");
        app.core.flush();
        app.asks().unwrap();
        app.gets(Answer { retry_after: Some(after.into()), ..says(503, "") });
        assert_eq!(app.waits(), Some(seconds));
        app.core.flush();
        app.in_use(true);
        assert_eq!(app.waits(), Some(seconds), "neither flush nor coming back ends it");
        app.pass(seconds);
        assert!(app.asks().is_some());
        // A wait of the library's own does end early.
        app.gets(says(500, ""));
        assert_eq!(app.waits(), Some(5.0));
        app.core.flush();
        assert!(app.asks().is_some());
    }
}

#[test]
fn a_switch_between_two_windows_is_not_an_end() {
    let mut app = App::new("windows");
    app.consent(true);
    app.in_use(true);
    app.pass(10.0);
    app.in_use(false);
    assert_eq!(app.waits(), Some(1.0));
    app.pass(0.9);
    app.track("a");
    app.in_use(true);
    app.pass(5.0);
    app.waits();
    assert_eq!(app.names(), ["app_opened", "a"]);
    app.in_use(false);
    let left = app.at().ts;
    app.in_use(false);
    app.pass(1.0);
    app.asks().expect("leaving the front sends");
    let closed = app.core.queue.iter().next_back().unwrap();
    assert_eq!((closed.event.name.as_str(), closed.event.ts), ("app_closed", left), "at the time it was left");
    // The thread had no turn in between, for example because the laptop slept.
    app.pass(10.0);
    app.in_use(true);
    app.in_use(false);
    app.pass(60.0);
    app.in_use(true);
    assert_eq!(app.names()[3..], ["app_opened", "app_closed", "app_opened"]);
    // The end of the app is an end at once.
    app.in_use(false);
    app.core.close(app.at(), std::time::Instant::now(), std::sync::mpsc::channel().0);
    assert_eq!(app.names().last().unwrap(), "app_closed");
}

#[test]
fn back_within_10_seconds_is_not_opened_again() {
    let mut app = App::new("back");
    app.consent(true);
    app.in_use(true);
    for away in [9.999, 10.0] {
        app.pass(20.0);
        app.in_use(false);
        app.pass(away);
        app.in_use(true);
    }
    assert_eq!(app.names(), ["app_opened", "app_closed", "app_closed", "app_opened"]);
    app.in_use(false);
    app.pass(2.0);
    app.reset();
    app.in_use(true);
    assert_eq!(app.names()[4..], ["app_closed", "app_opened"], "another session");
}

#[test]
fn every_event_of_a_visit_has_its_own_time() {
    let times = |app: &App| app.core.queue.iter().map(|w| w.event.ts - START).collect::<Vec<_>>();
    let mut app = App::new("times");
    app.consent(true);
    app.track("a"); // causes app_opened, which comes 1 ms before
    app.track("b");
    app.in_use(true);
    app.track("c");
    assert_eq!((app.names(), times(&app)), (["app_opened", "a", "b", "c"].map(String::from).to_vec(), vec![-1, 0, 1, 2]));
    // The correction still agrees: one batch, and the age of each event is right to a millisecond or two.
    app.pass(30.0);
    let (_, body) = app.asks().unwrap();
    assert_eq!((body["events"].as_array().unwrap().len(), &body["sent_at"]), (4, &json!(START + 30_000)));
    // A clock that somebody set back is not made right here.
    app.set_clock(-3_600_000);
    app.track("d");
    assert_eq!(times(&app).last(), Some(&(30_000 - 3_600_000)));

    // A burst does not run ahead of the clock for long. Then events share a time, and none is before the last one.
    let mut app = App::new("burst");
    app.consent(true);
    for i in 0..3000 {
        app.track("a");
        if i % 1000 == 999 { app.pass(0.05) }
    }
    let all = times(&app);
    assert!(all.is_sorted() && all[..50].windows(2).all(|w| w[0] < w[1]));
    assert_eq!((all[1000], all[2000], all[3000]), (100, 150, 200));
    app.pass(1.0);
    app.track("b");
    assert_eq!(times(&app).last(), Some(&1150));

    let mut app = App::new("times in use");
    app.consent(true);
    app.in_use(true);
    app.track("a");
    assert_eq!((app.names(), times(&app)), (["app_opened", "a"].map(String::from).to_vec(), vec![0, 1]));
}

#[test]
fn an_app_opens_once_for_each_use() {
    let mut app = App::new("opened");
    app.consent(true);
    app.track("a");
    app.in_use(true); // the window shows a moment after the start
    app.in_use(false);
    app.track("in the background");
    app.in_use(true);
    app.consent(false);
    app.consent(true);
    assert_eq!(app.names(), ["app_opened"], "agreed again while in use");
    app.reset();
    app.track("b");
    app.in_use(false);
    app.pass(3600.0);
    app.track("far away");
    app.in_use(true);
    assert_eq!(app.names(), ["app_opened", "app_opened", "b", "app_closed", "app_opened", "far away", "app_opened"]);
}

#[test]
fn a_too_large_batch_is_halved_until_it_fits() {
    let mut app = App::new("split");
    app.consent(true);
    for _ in 0..599 { app.track("a"); }
    let mut sizes = Vec::new();
    while let Some((_, body)) = app.asks() {
        let n = body["events"].as_array().unwrap().len();
        sizes.push(n);
        app.gets(if n > 200 { says(413, "") } else { receipt(&body) });
    }
    assert_eq!(sizes, [500, 250, 125, 250, 125, 250, 125, 225, 112, 113]);
    assert_eq!(app.status().waiting, 0);
}

#[test]
fn feedback_survives_a_restart_and_goes_before_events_with_the_same_id() {
    let mut app = App::new("first");
    app.consent(true);
    app.track("a");
    app.core.flush();
    app.feedback(FeedbackKind::Rating, Some(5), "");
    let (path, first) = app.asks().unwrap();
    assert_eq!((path.as_str(), &first["score"], &first["version"]), ("/v1/feedback", &json!(5), &json!("1.0")));
    let mut app = app.again(START + 1000);
    let (_, second) = app.asks().unwrap();
    assert_eq!(first, second);
    app.gets(says(200, json!({ "id": second["id"] })));
    assert_eq!(app.asks().unwrap().0, "/v1/batch");
}

#[test]
fn a_batch_stays_under_900_kb() {
    let mut app = App::new("bytes");
    app.consent(true);
    for _ in 0..200 { app.track_with("a", props! { "x" => "y".repeat(8000) }); }
    let (_, body) = app.asks().unwrap();
    assert!((800_000..900_000).contains(&body.to_string().len()));
}
