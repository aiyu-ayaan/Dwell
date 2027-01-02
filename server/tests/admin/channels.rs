//! Telling the team about new feedback, with a small ntfy server on this computer.
use super::setup::{KEY, Server, URL};
use axum::{Json, Router, extract::State, http::{HeaderMap, StatusCode}, routing::post};
use dwell_server::{admin::{Reader, send_due}, intake, secret::Key};
use reqwest::Method;
use serde_json::{Value, json};
use std::sync::{Arc, Mutex, atomic::{AtomicBool, Ordering}};
use uuid::Uuid;

#[derive(Default)]
struct Ntfy { got: Mutex<Vec<(String, Value)>>, down: AtomicBool }

async fn take(State(ntfy): State<Arc<Ntfy>>, headers: HeaderMap, Json(body): Json<Value>) -> StatusCode {
    if ntfy.down.load(Ordering::SeqCst) { return StatusCode::SERVICE_UNAVAILABLE }
    ntfy.got.lock().unwrap().push((headers.get("authorization").map(|h| h.to_str().unwrap().into()).unwrap_or_default(), body));
    StatusCode::OK
}

async fn listen(routes: Router) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, routes.into_make_service_with_connect_info::<std::net::SocketAddr>()).await });
    address
}

#[tokio::test]
async fn new_feedback_reaches_the_team_once_and_waits_while_the_service_is_down() {
    let s = Server::start().await;
    let mut owner = s.owner().await;
    let ntfy = Arc::new(Ntfy::default());
    let server = listen(Router::new().route("/", post(take)).with_state(ntfy.clone())).await;
    let (key, reader) = (Key::new(KEY).unwrap(), Reader::new(vec!["127.0.0.0/8".parse().unwrap()]).unwrap());
    let send = async || send_due(&s.pg, &key, &reader, URL).await.unwrap();
    // The pause between two messages is over.
    let later = async || { sqlx::query("UPDATE channel SET next_at = now()").execute(&s.pg).await.unwrap(); };
    let waiting = async || sqlx::query_scalar::<_, i64>("SELECT count(*) FROM channel_waiting").fetch_one(&s.pg).await.unwrap();
    let config = json!({ "kind": "ntfy", "server": server, "topic": "team", "token": "tk_secret" });

    // A service that does not answer is not saved.
    ntfy.down.store(true, Ordering::SeqCst);
    assert_eq!(owner.status(Method::POST, "/api/channels", json!({ "name": "Phone", "config": config })).await, 400);
    assert_eq!(owner.get("/api/channels").await, json!([]));
    ntfy.down.store(false, Ordering::SeqCst);
    let id = owner.json(Method::POST, "/api/channels", json!({ "name": "Phone", "config": config })).await["id"].as_str().unwrap().to_owned();
    assert_eq!(ntfy.got.lock().unwrap().pop().unwrap().0, "Bearer tk_secret");
    let listed = owner.get("/api/channels").await.to_string();
    assert!(listed.contains("Phone") && !listed.contains("tk_secret") && !listed.contains("team"), "{listed}");
    let stored: Vec<u8> = sqlx::query_scalar("SELECT config FROM channel").fetch_one(&s.pg).await.unwrap();
    assert!(!stored.windows(9).any(|w| w == b"tk_secret"));

    let app = owner.json(Method::POST, "/api/apps", json!({ "name": "Shop", "platforms": ["web"] })).await;
    let dev = owner.json(Method::POST, "/api/apps", json!({ "name": "Shop (dev)", "platforms": ["web"] })).await;
    sqlx::query("UPDATE app SET dev = true WHERE name = 'Shop (dev)'").execute(&s.pg).await.unwrap();
    let app_id: i32 = sqlx::query_scalar("SELECT id FROM app WHERE name = 'Shop'").fetch_one(&s.pg).await.unwrap();
    let intake = listen(intake::router(s.pg.clone(), Some(Key::new(KEY).unwrap())).unwrap()).await;
    let say = async |app: &Value, id: Uuid, text: &str| loop {
        let body = json!({ "id": id, "install": Uuid::new_v4(), "platform": "web", "version": "2.1", "kind": "rating", "score": 2, "message": text });
        match reqwest::Client::new().post(format!("{intake}/v1/feedback")).header("x-app-key", app["key"].as_str().unwrap()).json(&body).send().await.unwrap().status().as_u16() {
            503 => tokio::time::sleep(std::time::Duration::from_millis(50)).await, // the apps are not read yet
            status => break assert_eq!(status, 200),
        }
    };

    // Down: it stays, and the page says why.
    ntfy.down.store(true, Ordering::SeqCst);
    let first = Uuid::new_v4();
    say(&app, first, "Too slow").await;
    say(&app, first, "Too slow").await;
    say(&dev, Uuid::new_v4(), "Only a try").await;
    assert_eq!(waiting().await, 1, "a repeat and a development app tell nobody");
    send().await;
    let shown = owner.get("/api/channels").await;
    assert_eq!((&shown[0]["waiting"], &shown[0]["error"]), (&json!(1), &json!("The service answered with error 503")));
    send().await;
    assert_eq!(sqlx::query_scalar::<_, i32>("SELECT failures FROM channel").fetch_one(&s.pg).await.unwrap(), 1, "not tried again at once");

    // Up again: sent once.
    ntfy.down.store(false, Ordering::SeqCst);
    later().await;
    send().await;
    assert_eq!(ntfy.got.lock().unwrap().pop().unwrap().1, json!({ "topic": "team", "title": "Shop: Rating 2 of 5", "message": "Too slow\nWeb 2.1", "click": format!("{URL}/feedback/?app={app_id}") }));
    later().await;
    send().await;
    assert!(ntfy.got.lock().unwrap().is_empty() && waiting().await == 0);
    assert_eq!(owner.get("/api/channels").await[0]["error"], "");

    // Many at once are one message.
    for n in 0..3 { say(&app, Uuid::new_v4(), &format!("Number {n}")).await }
    later().await;
    send().await;
    let many = std::mem::take(&mut *ntfy.got.lock().unwrap());
    assert!(many.len() == 1 && many[0].1["title"] == "3 new pieces of feedback" && (0..3).all(|n| many[0].1["message"].as_str().unwrap().contains(&format!("Number {n}"))), "{many:?}");

    // Deleted feedback is not sent, and a pause keeps nothing for later.
    let gone = Uuid::new_v4();
    say(&app, gone, "Delete me").await;
    sqlx::query("DELETE FROM feedback WHERE id = $1").bind(gone).execute(&s.pg).await.unwrap();
    assert_eq!(waiting().await, 0);
    say(&app, Uuid::new_v4(), "Before the pause").await;
    assert_eq!(owner.status(Method::PUT, &format!("/api/channels/{id}"), json!({ "paused": true })).await, 204);
    say(&app, Uuid::new_v4(), "In the pause").await;
    assert_eq!(waiting().await, 0);
    assert_eq!(owner.status(Method::PUT, &format!("/api/channels/{id}"), json!({ "paused": false })).await, 204);

    assert_eq!(owner.status(Method::POST, &format!("/api/channels/{id}/test"), Value::Null).await, 200);
    assert_eq!(ntfy.got.lock().unwrap().len(), 1);
    assert_eq!(owner.status(Method::DELETE, &format!("/api/channels/{id}"), Value::Null).await, 204);
    assert_eq!(owner.get("/api/channels").await, json!([]));
    s.stop().await;
}

#[tokio::test]
async fn a_private_address_needs_leave_from_whoever_runs_dwell() {
    let s = Server::start().await;
    let mut owner = s.owner().await;
    for config in [json!({ "kind": "ntfy", "server": "https://10.0.0.1", "topic": "a" }), json!({ "kind": "email", "host": "10.0.0.1", "port": 587, "from": "a@x.example", "to": ["b@x.example"] })] {
        let answer = owner.send(Method::POST, "/api/channels", json!({ "name": "A", "config": config })).await;
        assert_eq!(answer.status(), 400);
        assert!(answer.json::<Value>().await.unwrap()["error"].as_str().unwrap().contains("LOGIN_NETWORKS"));
    }
    s.stop().await;
}
