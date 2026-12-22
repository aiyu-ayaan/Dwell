use super::fake::{App, START, receipt, says, token};
use serde_json::json;

fn linked(app: &mut App, sub: &str) {
    app.identify(sub);
    let (path, body) = app.asks().unwrap();
    assert_eq!(path, "/v1/identify");
    app.gets(says(200, json!({ "visitor": body["visitor"] })));
}

#[test]
fn the_same_person_is_linked_once() {
    let mut app = App::new("once");
    app.identify("7");
    assert_eq!(app.asks(), None, "not without consent");
    app.consent(true);
    linked(&mut app, "7");
    let visitor = app.core.state.visitor;
    let mut app = app.again(START + 1000);
    app.identify("7");
    assert_eq!((app.asks(), app.core.state.visitor), (None, visitor));
    app.identify("8");
    let (_, body) = app.asks().unwrap();
    assert_eq!(body["visitor"], json!(app.core.state.visitor));
    assert_ne!(app.core.state.visitor, visitor, "somebody else gets a visitor of their own");
}

#[test]
fn a_link_waits_across_a_restart_with_the_newest_token() {
    let mut app = App::new("newest");
    app.consent(true);
    app.identify("7");
    let (_, first) = app.asks().unwrap();
    app.identify("7");
    app.gets(says(403, "")); // for the first token
    let mut app = app.again(START + 1000);
    let (_, second) = app.asks().unwrap();
    assert_eq!(first["visitor"], second["visitor"]);
    assert_ne!(first["token"], second["token"]);
    app.identify("8"); // signed in as somebody else while the link of 7 was on its way
    assert_eq!(app.core.state.links.len(), 2);
    app.gets(says(200, json!({ "visitor": second["visitor"] })));
    assert_eq!((app.core.state.person.as_deref(), app.core.state.links[0].sub.as_str()), (None, "8"));
}

#[test]
fn after_409_a_new_visitor_is_linked() {
    let mut app = App::new("409");
    app.consent(true);
    app.identify("7");
    app.asks();
    app.gets(says(409, ""));
    let (_, body) = app.asks().unwrap();
    app.gets(says(200, json!({ "visitor": body["visitor"] })));
    assert_eq!((app.core.state.person.as_deref(), json!(app.core.state.visitor)), (Some("7"), body["visitor"].clone()));
    // For a visitor who signed out meanwhile there is nothing to try again.
    app.identify("8");
    app.asks();
    app.reset();
    let visitor = app.core.state.visitor;
    app.gets(says(409, ""));
    assert_eq!((app.core.state.links.len(), app.core.state.visitor), (0, visitor));
}

#[test]
fn after_a_sign_out_waiting_events_keep_their_visitor() {
    let mut app = App::new("reset");
    app.consent(true);
    app.track("before");
    let before = (app.core.state.install, app.core.state.visitor, app.core.state.session);
    app.reset();
    app.track("after");
    assert_eq!((app.names(), app.core.state.install), (["app_opened", "before", "app_opened", "after"].map(String::from).to_vec(), before.0));
    app.core.flush();
    let (_, body) = app.asks().unwrap();
    for (i, old) in [true, true, false, false].into_iter().enumerate() {
        assert_eq!((body["events"][i]["visitor"] == json!(before.1), body["events"][i]["session"] == json!(before.2)), (old, old));
    }
    app.gets(receipt(&body));
}

#[test]
fn withdrawn_consent_takes_links_with_it_and_odd_tokens_do_nothing() {
    let mut app = App::new("odd");
    app.consent(true);
    for odd in ["", "a.b.c", "..", &token(""), "e30.e30.x"] { app.core.identify(odd.into()); }
    assert!(app.core.state.links.is_empty());
    app.core.settle();
    assert!(app.status().problem.is_some());
    app.track("a");
    app.core.flush();
    let (_, body) = app.asks().unwrap();
    app.gets(receipt(&body));
    assert!(app.status().problem.is_some(), "a sent event does not hide it");
    app.identify("7");
    app.consent(false);
    assert_eq!(app.asks(), None);
    app.consent(true);
    linked(&mut app, "7");
}

/// Two running processes: the first one owns the folder.
fn two(name: &str) -> (App, App) {
    let mut owner = App::new(name);
    owner.consent(true);
    owner.track("a");
    owner.core.flush();
    let mut second = App::start(owner.core.config.clone(), START);
    assert!(second.status().consent && !second.status().saved);
    second.track("b");
    second.core.flush();
    (owner, second)
}

#[test]
fn a_no_reaches_every_running_process() {
    for by_owner in [true, false] {
        let (mut owner, mut second) = two(&format!("a no by {by_owner}"));
        if by_owner { owner.consent(false) } else { second.consent(false) }
        for app in [&mut owner, &mut second] {
            assert_eq!((app.asks(), app.status().consent, app.status().waiting), (None, false, 0));
            app.track("c");
            assert_eq!(app.status().waiting, 0);
        }
        // Another process that starts now knows it before its first turn, and so does the owner at its next start.
        assert!(!App::start(owner.core.config.clone(), START).status().consent);
        drop(second);
        assert!(!owner.again(START + 1000).status().consent);
    }
}

#[test]
fn a_yes_counts_where_it_was_said_and_at_the_next_start() {
    let (mut owner, mut second) = two("a yes");
    second.consent(false);
    // The owner had no turn since the no. What waited before it is deleted all the same.
    owner.consent(true);
    assert_eq!((owner.status().consent, owner.names().len()), (true, 0));
    owner.track("d");
    assert!(owner.asks().is_some());
    assert_eq!(owner.names(), ["app_opened", "d"]);
    assert_eq!((second.asks(), second.status().consent), (None, false), "the one that said no goes on with it");
    drop(second);
    assert!(App::start(owner.core.config.clone(), START).status().consent);
    let mut owner = owner.again(START + 1000);
    assert!(owner.asks().is_some() && owner.status().consent);

    // An owner that saw the no is not turned on again because a file went away.
    let (mut owner, mut second) = two("a yes elsewhere");
    second.consent(false);
    assert_eq!(owner.asks(), None);
    second.consent(true);
    assert_eq!((owner.asks(), owner.status().consent, second.status().consent), (None, false, true));
}

#[test]
fn a_no_needs_neither_the_thread_nor_the_state_file() {
    let mut app = App::new("no at once");
    app.consent(true);
    app.track("a");
    // The thread hangs in a slow disk, and then the process is killed.
    app.dwell.set_consent(false);
    let mut app = app.again(START + 1000);
    assert!(!app.status().consent);
    assert_eq!((app.asks(), app.status().waiting), (None, 0));

    app.consent(true);
    std::fs::create_dir(app.folder().join("state.next")).unwrap();
    app.consent(false);
    assert!(app.status().problem.unwrap().contains("memory only"));
    assert!(!app.again(START + 2000).status().consent);
}

#[test]
fn an_answer_that_cannot_be_saved_is_a_problem() {
    let mut app = App::new("no folder");
    app.consent(true);
    std::fs::remove_dir_all(app.folder()).unwrap();
    std::fs::write(app.folder(), "").unwrap();
    app.consent(false);
    let s = app.status();
    assert!(!s.consent && !s.saved && s.problem.unwrap().contains("the answer about consent"));
    // The storage is back.
    std::fs::remove_file(app.folder()).unwrap();
    app.consent(false);
    assert!(app.folder().join("refused").exists() && !app.status().problem.unwrap_or_default().contains("the answer"));

    // A no that nobody can take away stays a no.
    let mut app = App::new("stuck");
    std::fs::create_dir(app.folder().join("refused")).unwrap();
    app.consent(true);
    assert_eq!(app.asks(), None);
    let s = app.status();
    assert!(!s.consent && s.problem.unwrap().contains("the answer about consent"));
}
