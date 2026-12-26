use crate::setup::*;
use dwell_server::{attest, builds, intake, secret::Key};
use reqwest::Method;
use serde_json::{Value, json};

#[tokio::test]
async fn builds_are_seen_allowed_and_bounded() {
    let s = Server::start().await;
    let mut owner = s.owner().await;
    let app = owner.json(Method::POST, "/api/apps", json!({ "name": "A", "platforms": ["android"] })).await["id"].as_i64().unwrap();
    let (path, hash) = (format!("/api/apps/{app}/android-builds"), "ab".repeat(32));
    assert_eq!(owner.status(Method::POST, &path, json!({ "package": "a.b", "sha256": "ab".repeat(20) })).await, 400);
    assert_eq!(owner.status(Method::POST, &path, json!({ "package": "a.b", "sha256": (["AB"; 32].join(":")) })).await, 204);

    // The allowed one, and more made-up ones than are kept.
    let mut seen = vec![(app as i32, "a.b".to_owned(), hash.clone())];
    seen.extend((0..30).map(|i| (app as i32, format!("made.up{i}"), hash.clone())));
    builds::seen(&s.pg, seen.clone()).await.unwrap();
    builds::seen(&s.pg, seen).await.unwrap();
    let got = owner.get(&path).await;
    assert_eq!(got["only_listed"], false);
    let list = got["builds"].as_array().unwrap();
    assert_eq!(list.len(), 21, "{list:?}");
    assert!(list[0]["allowed"] == true && list[0]["last_seen"] != Value::Null, "{}", list[0]);
    assert_eq!(owner.status(Method::DELETE, &format!("{path}/a.b/{hash}"), Value::Null).await, 204);
    s.stop().await;
}

#[tokio::test]
async fn an_app_that_wants_proof_takes_android_only_with_a_pass() {
    let s = Server::start().await;
    let mut owner = s.owner().await;
    let made = owner.json(Method::POST, "/api/apps", json!({ "name": "A", "platforms": ["android", "web"] })).await;
    let (app, app_key) = (made["id"].as_i64().unwrap() as i32, made["key"].as_str().unwrap().to_owned());
    let (path, hash) = (format!("/api/apps/{app}/android-builds"), "ab".repeat(32));
    assert_eq!(owner.status(Method::POST, &path, json!({ "package": "a.b", "sha256": hash })).await, 204);
    assert_eq!(owner.status(Method::PUT, &path, json!({ "only_listed": true })).await, 204);
    assert_eq!(owner.get(&path).await["only_listed"], true);

    let routes = intake::router(s.pg.clone(), Some(Key::new(KEY).unwrap())).unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, routes.into_make_service_with_connect_info::<std::net::SocketAddr>()).await });
    let http = reqwest::Client::new();
    let ask = async |platform: &str, pass: &str| loop {
        let answer = http.post(format!("{address}/v1/config")).header("x-app-key", &app_key).header("x-dwell-pass", pass).json(&json!({ "install": uuid::Uuid::new_v4(), "platform": platform, "version": "1" })).send().await.unwrap();
        // Until the intake knows the keys.
        if answer.headers().get("retry-after").is_some_and(|v| v == "5") { tokio::time::sleep(std::time::Duration::from_millis(50)).await; continue }
        break (answer.status().as_u16(), answer.headers().get("x-dwell-challenge").map(|v| v.to_str().unwrap().to_owned()));
    };
    let pass = |package: &str| attest::pass(&Key::new(KEY).unwrap(), app, package, &hash, chrono::Utc::now().timestamp());

    assert_eq!(ask("web", "").await, (200, None));
    assert_eq!(ask("desktop", "").await, (503, None), "a platform the app does not have");
    let (status, challenge) = ask("android", "").await;
    assert_eq!(status, 503);
    let challenge = challenge.unwrap();
    assert!(attest::challenge_is_ours(&Key::new(KEY).unwrap(), app, &challenge, chrono::Utc::now().timestamp()));
    assert_eq!(ask("android", "made up").await.0, 503);
    assert_eq!(ask("android", &pass("a.other")).await.0, 503);
    assert_eq!(ask("android", &pass("a.b")).await.0, 200);

    for (agreed, status) in [(false, 200), (true, 503)] {
        let body = json!({ "install": uuid::Uuid::new_v4(), "platform": "android", "sent_at": 1, "choices": [{ "purpose": "analytics", "agreed": agreed, "at": 1 }] });
        let got = http.post(format!("{address}/v1/consent")).header("x-app-key", &app_key).json(&body).send().await.unwrap();
        assert_eq!(got.status().as_u16(), status, "agreed {agreed}: a no counts without proof");
    }

    // A chain that proves nothing is refused, and nothing is written down.
    let proof = http.post(format!("{address}/v1/attest")).header("x-app-key", &app_key).json(&json!({ "challenge": challenge, "chain": ["AQID", "BA=="] })).send().await.unwrap();
    assert_eq!((proof.status().as_u16(), proof.json::<Value>().await.unwrap()["error"].clone()), (422, json!("chain")));
    assert_eq!(owner.get(&path).await["builds"].as_array().unwrap().len(), 1);
    s.stop().await;
}
