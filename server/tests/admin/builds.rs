use crate::setup::*;
use dwell_server::builds;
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
    let list = owner.get(&path).await;
    let list = list.as_array().unwrap();
    assert_eq!(list.len(), 21, "{list:?}");
    assert!(list[0]["allowed"] == true && list[0]["last_seen"] != Value::Null, "{}", list[0]);
    assert_eq!(owner.status(Method::DELETE, &format!("{path}/a.b/{hash}"), Value::Null).await, 204);
    s.stop().await;
}
