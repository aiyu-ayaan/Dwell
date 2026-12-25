//! Through the public functions, with the real thread, clock and connection.
use super::fake::token;
use super::folder;
use super::server::{Server, good};
use crate::{Config, Dwell, FeedbackKind};
use serde_json::{Value, json};
use std::path::Path;
use std::sync::atomic::Ordering::Relaxed;
use std::time::{Duration, Instant};

fn config(url: &str, folder: &Path) -> Config { Config::new(url, "app_x", "1.0", folder) }
fn until(what: &str, done: impl Fn() -> bool) {
    let start = Instant::now();
    while !done() { assert!(start.elapsed().as_secs() < 10, "{what}"); std::thread::sleep(Duration::from_millis(2)); }
}
fn everywhere<T: Send + Sync + Clone + 'static>(_: &T) {}

#[test]
fn a_whole_run_arrives_before_close_ends() {
    let (server, folder) = (Server::start(good), folder("run"));
    let dwell = Dwell::start(config(&server.url, &folder));
    everywhere(&dwell);
    until("controls are asked for at the start", || server.paths().len() == 1);
    dwell.set_consent(true);
    dwell.set_in_use(true);
    dwell.track("a", props! {});
    dwell.identify(token("7"));
    assert!(dwell.feedback(FeedbackKind::Rating, Some(4), "") && !dwell.feedback(FeedbackKind::Idea, None, " "));
    dwell.close(Duration::from_secs(10));
    let paths = server.paths();
    assert_eq!((paths[0].as_str(), paths.iter().filter(|p| *p == "/v1/identify").count(), paths.iter().filter(|p| *p == "/v1/feedback").count()), ("/v1/config", 1, 1));
    let names: Vec<Value> = server.asked.lock().unwrap().iter().filter_map(|a| a.body["events"].as_array()).flatten().map(|e| e["name"].clone()).collect();
    assert_eq!(names, ["app_opened", "a", "app_closed"]);
    let s = dwell.status();
    assert!(s.consent && s.saved && s.waiting == 0 && s.messages == 0 && s.last_sent.is_some() && s.problem.is_none(), "{s:?}");
    dwell.track("late", props! {});
    dwell.close(Duration::from_secs(10));
    assert!(Dwell::start(config(&server.url, &folder)).status().saved, "the folder is free again");
}

#[test]
fn a_server_that_hangs_keeps_nothing_from_the_disk() {
    let (server, folder) = (Server::start(|_| loop { std::thread::park() }), folder("hang"));
    let dwell = Dwell::start(config(&server.url, &folder));
    dwell.set_consent(true);
    for i in 0..50 { dwell.track("a", props! { "i" => i }); }
    let start = Instant::now();
    dwell.clone().close(Duration::from_millis(50));
    assert!(start.elapsed() < Duration::from_secs(2));
    drop(dwell);
    let dwell = Dwell::start(config("http://localhost:1", &folder));
    until("the events are still there", || dwell.status().waiting == 51);
    dwell.track("b", props! {});
    drop(dwell); // without close
    let dwell = Dwell::start(config("http://localhost:1", &folder));
    until("the last one too", || dwell.status().waiting == 52);
}

#[test]
fn a_folder_that_cannot_be_used_does_not_stop_the_app() {
    let (server, file) = (Server::start(good), folder("file").join("a"));
    std::fs::write(&file, "").unwrap();
    let dwell = Dwell::start(config(&server.url, &file));
    assert!(!dwell.status().saved && dwell.status().problem.is_some());
    dwell.set_consent(true);
    dwell.track("a", props! {});
    dwell.close(Duration::from_secs(10));
    assert!(server.paths().contains(&"/v1/batch".into()));
    let dwell = Dwell::start(config("http://dwell.example.com", &folder("url")));
    assert!(dwell.status().problem.unwrap().contains("https"));
}

#[test]
fn a_page_calls_with_the_names_of_the_typescript_library() {
    let server = Server::start(|a| if a.path == "/v1/config" { super::server::answer(200, "etag: \"1\"\r\n", "{\"values\":{\"a\":1}}") } else { good(a) });
    let dwell = Dwell::start(config(&server.url, &folder("call")).controls(crate::ControlSettings { defaults: props! { "b" => 2 }, ..Default::default() }));
    assert!(["changed", "waiting"].contains(&dwell.call("config.refresh", json!([])).unwrap().as_str().unwrap()));
    until("the answer", || dwell.config().info().waiting);
    assert_eq!(dwell.call("config.apply", json!([])), Ok(json!(true)));
    let snapshot = dwell.call("config.snapshot", Value::Null).unwrap();
    assert_eq!((&snapshot["values"], &snapshot["defaults"], &snapshot["info"]["waiting"], snapshot["info"]["lastAnswer"].is_i64()), (&json!({ "a": 1 }), &json!({ "b": 2 }), &json!(false), true));
    for (method, args) in [("setConsent", json!([true])), ("setInUse", json!([true])), ("track", json!(["a", { "x": 1 }])), ("track", json!(["b"])), ("track", json!(["c", null])), ("identify", json!([token("7")])), ("reset", json!([])), ("setDetails", json!([{ "plan": "pro" }])), ("flush", json!([]))] {
        assert_eq!(dwell.call(method, args), Ok(Value::Null), "{method}");
    }
    assert_eq!(dwell.call("feedback", json!(["rating", 5, ""])), Ok(json!(true)));
    assert_eq!(dwell.call("feedback", json!(["idea", null, ""])), Ok(json!(false)));
    for (method, args) in [("nothing", json!([])), ("setConsent", json!([])), ("setConsent", json!("yes")), ("track", json!([1])), ("track", json!(["a", [1]])), ("identify", json!({})), ("feedback", json!(["praise", 5, ""])), ("feedback", json!(["rating", 4.5, ""])), ("feedback", json!(["rating", 99999999, ""])), ("setDetails", json!([1]))] {
        assert!(dwell.call(method, args.clone()).is_err(), "{method} {args}");
    }
    dwell.close(Duration::from_secs(10));
    let status = dwell.call("status", json!([])).unwrap();
    let mut keys: Vec<_> = status.as_object().unwrap().keys().map(String::as_str).collect();
    keys.sort();
    assert_eq!(keys, ["consent", "dropped", "lastSent", "messages", "needsToken", "problem", "refusedElsewhere", "saved", "waiting"]);
    assert_eq!((&status["waiting"], &status["messages"], &status["dropped"]), (&json!(0), &json!(0), &json!({ "full": 0, "refused": 0, "invalid": 0 })));
}

/// Started again by the test below as another process.
#[test]
fn a_second_process() {
    let (Ok(url), Ok(folder)) = (std::env::var("DWELL_TEST_URL"), std::env::var("DWELL_TEST_FOLDER")) else { return };
    let dwell = Dwell::start(config(&url, folder.as_ref()));
    let s = dwell.status();
    assert!(s.consent && !s.saved && s.problem.unwrap().contains("another process"));
    dwell.track("second", props! {});
    dwell.close(Duration::from_secs(10));
}

#[test]
fn two_processes_on_one_folder_are_one_install() {
    let (server, folder) = (Server::start(good), folder("two"));
    let first = Dwell::start(config(&server.url, &folder));
    first.set_consent(true);
    first.track("first", props! {});
    until("saved", || first.status().waiting == 2);
    let second = std::process::Command::new(std::env::current_exe().unwrap()).args(["--exact", "tests::api::a_second_process"]).env("DWELL_TEST_URL", &server.url).env("DWELL_TEST_FOLDER", &folder).output().unwrap();
    assert!(second.status.success(), "{}", String::from_utf8_lossy(&second.stdout));
    assert_eq!(first.status().waiting, 2, "each process sends its own");
    first.close(Duration::from_secs(10));
    let asked = server.asked.lock().unwrap();
    let batches: Vec<_> = asked.iter().filter(|a| a.path == "/v1/batch").map(|a| (&a.body["install"], &a.body["events"][0]["visitor"], a.body["events"].as_array().unwrap().last().unwrap()["name"].as_str().unwrap())).collect();
    assert_eq!((batches.len(), batches[0].0 == batches[1].0, batches[0].1 == batches[1].1), (2, true, true));
    assert_eq!((batches[0].2, batches[1].2), ("second", "first"));
}

/// Started again by the test below, because the proxy comes from the environment of a process.
#[test]
fn behind_a_proxy() {
    let (Ok(url), Ok(_)) = (std::env::var("DWELL_TEST_URL"), std::env::var("HTTP_PROXY")) else { return };
    let dwell = Dwell::start(config(&url, &folder("proxy")));
    dwell.feedback(FeedbackKind::Idea, None, "private");
    dwell.close(Duration::from_secs(10));
    let dwell = Dwell::start(config("https://dwell.invalid", &folder("proxy")));
    dwell.feedback(FeedbackKind::Idea, None, "private");
    dwell.close(Duration::from_secs(10));
}

#[test]
fn what_is_not_encrypted_never_goes_through_a_proxy() {
    let (server, proxy) = (Server::start(good), std::net::TcpListener::bind("127.0.0.1:0").unwrap());
    let address = format!("http://{}", proxy.local_addr().unwrap());
    let seen = std::thread::spawn(move || { let mut line = String::new(); std::io::BufRead::read_line(&mut std::io::BufReader::new(proxy.accept().unwrap().0), &mut line).unwrap(); line });
    let mut child = std::process::Command::new(std::env::current_exe().unwrap());
    for name in ["NO_PROXY", "no_proxy", "ALL_PROXY", "all_proxy"] { child.env_remove(name); }
    for name in ["HTTP_PROXY", "http_proxy", "HTTPS_PROXY", "https_proxy"] { child.env(name, &address); }
    let ended = child.args(["--exact", "tests::api::behind_a_proxy"]).env("DWELL_TEST_URL", &server.url).output().unwrap();
    assert!(ended.status.success());
    assert!(seen.join().unwrap().starts_with("CONNECT dwell.invalid:443"), "only the encrypted one, and through a tunnel");
    assert!(server.paths().contains(&"/v1/feedback".into()));
}

#[test]
fn an_answer_about_consent_is_on_the_disk_when_the_call_returns() {
    let folder = folder("saved");
    let settings = crate::ControlSettings { apply: crate::Apply::AtOnce, ..Default::default() };
    let ready = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let open = ready.clone();
    let server = Server::start(move |a| if a.path == "/v1/config" { while !open.load(Relaxed) { std::thread::sleep(Duration::from_millis(2)) } super::server::answer(200, "", "{\"values\":{\"a\":1}}") } else { good(a) });
    let dwell = Dwell::start(config(&server.url, &folder).controls(settings));
    let saved = || serde_json::from_slice::<Value>(&std::fs::read(folder.join("dwell/state.json")).unwrap()).unwrap()["analytics"].clone();
    let (tell, told) = std::sync::mpsc::channel();
    let again = dwell.clone();
    let stop = dwell.config().on_change(move |_| { let start = Instant::now(); again.set_consent(false); let _ = tell.send(start.elapsed()); });
    for i in 0..40 {
        let yes = i % 2 == 0;
        dwell.track("a", props! {});
        dwell.set_consent(yes);
        assert_eq!(saved(), json!(yes), "{i}");
    }
    dwell.set_consent(true);
    ready.store(true, Relaxed);
    assert!(told.recv_timeout(Duration::from_secs(5)).unwrap() < Duration::from_millis(500), "a listener does not wait for its own thread");
    until("the no of the listener", || saved() == json!(false));
    stop();
}
