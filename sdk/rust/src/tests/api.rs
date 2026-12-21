//! Through the public functions, with the real thread, clock and connection.
use super::fake::token;
use super::folder;
use super::server::{Server, good};
use crate::{Config, Dwell, FeedbackKind, props};
use serde_json::{Value, json};
use std::path::Path;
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
