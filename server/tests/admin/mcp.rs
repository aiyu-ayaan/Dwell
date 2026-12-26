use crate::setup::*;
use reqwest::Method;
use serde_json::{Value, json};

async fn send(server: &Server, token: &str, body: Value) -> reqwest::Response {
    reqwest::Client::new().post(format!("{}/mcp", server.address)).bearer_auth(token).json(&body).send().await.unwrap()
}

async fn call(server: &Server, token: &str, name: &str, arguments: Value) -> (bool, String) {
    let answer: Value = send(server, token, json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": arguments } })).await.json().await.unwrap();
    (!answer["result"]["isError"].as_bool().unwrap(), answer["result"]["content"][0]["text"].as_str().unwrap().into())
}

async fn listed(server: &Server, token: &str) -> Vec<String> {
    let answer: Value = send(server, token, json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" })).await.json().await.unwrap();
    answer["result"]["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap().into()).collect()
}

#[tokio::test]
async fn an_agent_does_what_its_token_and_its_member_allow() {
    let s = Server::start().await;
    let mut owner = s.owner().await;
    let app = owner.json(Method::POST, "/api/apps", json!({ "name": "A", "platforms": ["web"] })).await["id"].as_i64().unwrap();
    let mut token = async |can_change: bool| owner.json(Method::POST, "/api/me/agents", json!({ "name": "Claude", "can_change": can_change })).await["token"].as_str().unwrap().to_owned();
    let (reader, writer) = (token(false).await, token(true).await);

    assert_eq!(send(&s, "dwell_agent_wrong", json!({ "id": 1, "method": "ping" })).await.status(), 401);
    let hello: Value = send(&s, &reader, json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": { "protocolVersion": "2025-06-18" } })).await.json().await.unwrap();
    assert_eq!(hello["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(send(&s, &reader, json!({ "jsonrpc": "2.0", "method": "notifications/initialized" })).await.status(), 202);

    assert!(!listed(&s, &reader).await.contains(&"create_control".into()));
    assert!(listed(&s, &writer).await.contains(&"create_control".into()));
    for topic in ["overview", "onboarding", "controls", "metrics", "web", "android", "rust", "api"] { assert!(call(&s, &reader, "guide", json!({ "topic": topic })).await.0, "{topic}"); }

    let control = json!({ "app": app, "key": "dark", "kind": "switch", "name": "Dark", "value": false });
    // A reading token cannot change, also when it calls a tool it was not shown.
    assert!(!call(&s, &reader, "create_control", control.clone()).await.0);
    let made = call(&s, &writer, "create_control", control).await;
    assert!(made.0, "{}", made.1);
    let controls = call(&s, &reader, "list_controls", json!({})).await;
    assert!(controls.0 && controls.1.contains("\"dark\""), "{}", controls.1);
    let preview = call(&s, &reader, "preview_control", json!({ "app": app, "key": "dark", "name": "Dark", "value": true })).await;
    assert!(preview.0, "{}", preview.1);
    // A name with a slash stays one part of the path.
    let described = call(&s, &writer, "describe_event", json!({ "app": app, "name": "a/b ?#%", "title": "A" })).await;
    assert!(described.0, "{}", described.1);
    let events = call(&s, &reader, "list_events", json!({ "app": app })).await;
    assert!(events.1.contains("a/b ?#%"), "{}", events.1);
    let report = call(&s, &reader, "get_overview", json!({ "app": app, "days": 7 })).await;
    assert!(report.0, "{}", report.1);
    let funnel = call(&s, &reader, "get_funnel", json!({ "app": app, "steps": ["a", "b"], "hours": 1 })).await;
    assert!(funnel.0, "{}", funnel.1);

    let file = call(&s, &reader, "get_connect_file", json!({ "app": app })).await;
    let file: Value = serde_json::from_str(&file.1).unwrap();
    assert!(file["url"] == URL && file["appKey"].as_str().unwrap().starts_with("app_"), "{file}");

    let new = json!({ "name": "Notes", "platforms": ["android", "web"], "time_zone": "Europe/Berlin" });
    assert!(!call(&s, &reader, "create_app", new.clone()).await.0);
    let made = call(&s, &writer, "create_app", new).await;
    let made: Value = serde_json::from_str(&made.1).unwrap();
    let state = call(&s, &reader, "check_connection", json!({ "app": made["id"] })).await;
    let state: Value = serde_json::from_str(&state.1).unwrap();
    assert_eq!((state["connected"].clone(), state["missing"].clone()), (json!([]), json!(["web", "android"])), "{state}");
    assert!(!call(&s, &reader, "check_connection", json!({ "app": 999999 })).await.0);

    // Removing the token ends it.
    let id = owner.get("/api/me/agents").await[0]["id"].as_i64().unwrap();
    assert_eq!(owner.status(Method::DELETE, &format!("/api/me/agents/{id}"), Value::Null).await, 204);
    assert_eq!(send(&s, &writer, json!({ "id": 1, "method": "ping" })).await.status(), 401);
    s.stop().await;
}
