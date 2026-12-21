use super::fake::{App, START, says};
use super::folder;
use crate::{Apply, Config, ControlSettings, Refreshed, Source};
use crate::world::Answer;
use serde_json::{Value, json};
use std::sync::{Arc, Mutex, mpsc::channel};

fn start(name: &str, controls: ControlSettings) -> App {
    let mut app = App::start(Config::new("http://localhost:1", "app_x", "1.0", folder(name)).language("de").system("linux").system_version("7.3").controls(controls), START);
    (app.core.asking.missing, app.core.asking.asked) = (true, None);
    app
}
fn values(values: Value) -> Answer { Answer { etag: Some(format!("\"{}\"", values["a"])), ..says(200, json!({ "values": values })) } }

#[test]
fn asks_at_the_start_then_only_while_in_use() {
    let mut app = start("ask", ControlSettings { details: props! { "plan" => "pro", "list" => vec![1] }, ..Default::default() });
    let (path, body) = app.asks().unwrap();
    assert_eq!((path.as_str(), &body), ("/v1/config", &json!({ "install": app.core.state.install, "platform": "desktop", "version": "1.0", "language": "de", "system": "linux", "system_version": "7.3", "details": { "plan": "pro" } })));
    app.gets(values(json!({ "a": 1 })));
    assert_eq!(app.waits(), None);
    app.in_use(true);
    assert_eq!(app.waits(), Some(900.0));
    app.core.set_details(props! { "plan" => "pro" });
    assert_eq!(app.waits(), Some(900.0), "nothing changed");
    app.core.set_details(props! { "plan" => "free" });
    assert_eq!(app.waits(), Some(10.0));
    app.pass(10.0);
    assert_eq!(app.asks().unwrap().1["details"], json!({ "plan": "free" }));
    app.gets(says(304, ""));
    app.in_use(false);
    app.pass(5000.0);
    assert_eq!(app.waits(), None);
    app.in_use(true);
    assert_eq!(app.asks().unwrap().0, "/v1/config", "the app came back after more than the interval");
}

#[test]
fn settings_have_limits() {
    for (refresh_seconds, debug, gives) in [(5, false, 60.0), (5, true, 10.0), (300, false, 300.0)] {
        let mut app = start("limits", ControlSettings { refresh_seconds, debug, timeout_seconds: 500, ..Default::default() });
        let crate::core::Next::Send(r) = app.core.next() else { panic!() };
        assert_eq!(r.timeout.as_secs(), 30);
        app.gets(values(json!({})));
        app.in_use(true);
        assert_eq!(app.waits(), Some(gives));
    }
}

#[test]
fn new_values_wait_for_apply_or_the_next_start_and_listeners_are_told() {
    let mut app = start("apply", ControlSettings { defaults: props! { "a" => 0, "b" => "built in" }, ..Default::default() });
    let told = Arc::new(Mutex::new(Vec::new()));
    let list = told.clone();
    let stop = app.config().on_change(move |keys| list.lock().unwrap().extend(keys.to_vec()));
    let _ = app.config().on_change(|_| panic!("a broken listener"));
    app.asks();
    app.gets(values(json!({ "a": 1, "b": "built in" })));
    assert_eq!((app.config().whole_number("a", None), app.config().whole_number("a", 7), app.config().source("a"), app.config().source("c")), (0, 7, Source::Default, Source::None));
    assert!(app.config().info().waiting && app.config().apply() && !app.config().apply());
    assert_eq!((app.config().whole_number("a", 7), app.config().source("a"), told.lock().unwrap().clone()), (1, Source::Server, vec!["a".to_string()]));
    stop();
    let mut app = app.again(START + 1000);
    assert_eq!((app.config().text("b", None), app.config().info().last_answer), ("built in".into(), Some(START)));
    app.pass(900.0);
    app.in_use(true);
    app.asks().unwrap();
    app.gets(values(json!({ "b": "new" })));
    assert_eq!(app.config().whole_number("a", 7), 1);
    let app = app.again(START + 2000);
    assert_eq!((app.config().whole_number("a", 7), app.config().text("b", "x")), (7, "new".into()), "a control that is gone has the built-in value again");
    assert_eq!(told.lock().unwrap().len(), 1);
}

#[test]
fn at_once_counts_when_it_arrives() {
    let mut app = start("once", ControlSettings { apply: Apply::AtOnce, ..Default::default() });
    app.asks();
    app.gets(values(json!({ "a": 1 })));
    assert_eq!((app.config().whole_number("a", 0), app.config().info().waiting), (1, false));
}

#[test]
fn refresh_says_what_happened() {
    let mut app = start("refresh", ControlSettings::default());
    let ask = |app: &mut App| { let (tell, told) = channel(); app.core.refresh(tell); told };
    app.asks();
    let told = ask(&mut app); // joins the question of the start
    app.gets(values(json!({ "a": 1 })));
    assert_eq!(told.try_recv(), Ok(Refreshed::Changed));
    assert_eq!(ask(&mut app).try_recv(), Ok(Refreshed::Waiting), "at most once in 10 seconds");
    for (answer, gives) in [(values(json!({ "a": 1 })), Refreshed::Same), (says(304, ""), Refreshed::Same), (says(500, ""), Refreshed::Failed), (says(401, ""), Refreshed::Failed)] {
        app.pass(10.0);
        let told = ask(&mut app);
        assert_eq!(app.asks().unwrap().0, "/v1/config");
        app.gets(answer);
        assert_eq!(told.try_recv(), Ok(gives));
    }
    app.pass(80_000.0);
    assert_eq!(ask(&mut app).try_recv(), Ok(Refreshed::Waiting), "the server said a day");
    // Events have a wait of their own.
    app.consent(true);
    app.track("a");
    app.core.flush();
    assert_eq!(app.asks().unwrap().0, "/v1/batch");
    // From another thread, as an app does it.
    let shared = app.core.shared.clone();
    let caller = std::thread::spawn(move || shared.controls.refresh(std::time::Duration::from_secs(5)));
    while !caller.is_finished() { app.work(); std::thread::yield_now(); }
    assert_eq!(caller.join().unwrap(), Refreshed::Waiting);
    assert_eq!(app.config().refresh(std::time::Duration::ZERO), Refreshed::Waiting);
}

#[test]
fn deep_values_never_cost_the_consent() {
    for levels in 90..130 {
        let mut app = start("deep", ControlSettings::default());
        app.consent(true);
        app.asks();
        app.gets(says(200, format!("{{\"values\":{{\"a\":{}1{}}}}}", "[".repeat(levels), "]".repeat(levels))));
        let (install, saved) = (app.core.state.install, app.core.state.controls.values.len());
        let app = app.again(START + 1000);
        assert_eq!((app.core.state.analytics, app.core.state.install, app.core.state.controls.values.len()), (true, install, saved), "{levels} levels");
    }
}
