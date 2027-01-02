use crate::setup::*;
use reqwest::Method;
use serde_json::{Value, json};

/// Every route with every role. A new route belongs in this table.
#[tokio::test]
async fn every_route_with_every_role() {
    let s = Server::start().await;
    let mut owner = s.owner().await;
    let app = json!({ "name": "A", "platforms": ["web"] });
    let (one, two) = (owner.json(Method::POST, "/api/apps", app.clone()).await, owner.json(Method::POST, "/api/apps", app.clone()).await);
    let (one, two) = (one["id"].as_i64().unwrap(), two["id"].as_i64().unwrap());
    let only_one = json!({ "apps": { one.to_string(): "editor" } });
    let mut people = [s.browser(), s.member(&mut owner, only_one).await, s.member(&mut owner, json!({ "role": "viewer" })).await, s.member(&mut owner, json!({ "role": "editor" })).await, owner];

    let (get, post, put, delete) = (Method::GET, Method::POST, Method::PUT, Method::DELETE);
    let (none, item) = (Value::Null, uuid::Uuid::nil());
    // Nobody signed in, editor of app one, viewer of all, editor of all, owner. "Missing" things give the owner 404.
    let table: Vec<(Method, String, Value, [u16; 5])> = vec![
        (get.clone(), "/api/me".into(), none.clone(), [401, 200, 200, 200, 200]),
        (get.clone(), "/api/apps".into(), none.clone(), [401, 200, 200, 200, 200]),
        (get.clone(), "/api/me/agents".into(), none.clone(), [401, 200, 200, 200, 200]),
        (post.clone(), "/api/me/agents".into(), json!({ "name": "Claude" }), [401, 201, 201, 201, 201]),
        (delete.clone(), "/api/me/agents/999".into(), none.clone(), [401, 404, 404, 404, 404]),
        (post.clone(), "/api/apps".into(), app, [401, 403, 403, 403, 201]),
        (get.clone(), format!("/api/apps/{one}/keys"), none.clone(), [401, 200, 200, 200, 200]),
        (get.clone(), format!("/api/apps/{two}/keys"), none.clone(), [401, 404, 200, 200, 200]),
        (get.clone(), format!("/api/apps/{two}/android-builds"), none.clone(), [401, 404, 200, 200, 200]),
        (post.clone(), format!("/api/apps/{two}/android-builds"), json!({ "package": "a.b", "sha256": "ab".repeat(32) }), [401, 404, 403, 204, 204]),
        (put.clone(), format!("/api/apps/{two}/android-builds"), json!({ "only_listed": false }), [401, 404, 403, 204, 204]),
        (delete.clone(), format!("/api/apps/{two}/android-builds/a.b/{}", "cd".repeat(32)), none.clone(), [401, 404, 403, 404, 404]),
        (get.clone(), format!("/api/apps/{two}/connect-file"), none.clone(), [401, 404, 200, 200, 200]),
        (post.clone(), format!("/api/apps/{one}/keys"), none.clone(), [401, 201, 403, 201, 201]),
        (post.clone(), format!("/api/apps/{two}/keys"), none.clone(), [401, 404, 403, 201, 201]),
        (post.clone(), "/api/apps/999/keys".into(), none.clone(), [401, 404, 403, 404, 404]),
        (delete.clone(), format!("/api/apps/{one}/keys/missing"), none.clone(), [401, 404, 403, 404, 404]),
        (delete.clone(), format!("/api/apps/{two}/keys/missing"), none.clone(), [401, 404, 403, 404, 404]),
        (post.clone(), format!("/api/apps/{two}/sign-in-key"), none.clone(), [401, 404, 403, 201, 201]),
        (post.clone(), "/api/apps/999/sign-in-key".into(), none.clone(), [401, 404, 403, 404, 404]),
        (delete.clone(), format!("/api/apps/{two}/sign-in-key"), none.clone(), [401, 404, 403, 204, 404]),
        (get.clone(), format!("/api/apps/{two}/login"), none.clone(), [401, 404, 200, 200, 200]),
        (put.clone(), format!("/api/apps/{two}/login"), json!({ "kind": "oidc", "issuer": "https://10.0.0.1", "audiences": ["us"] }), [401, 404, 403, 400, 400]),
        (delete.clone(), format!("/api/apps/{two}/login"), none.clone(), [401, 404, 403, 404, 404]),
        (post.clone(), format!("/api/apps/{two}/login/test"), json!({ "kind": "oidc", "issuer": "https://10.0.0.1", "audiences": ["us"] }), [401, 404, 403, 400, 400]),
        (get.clone(), "/api/controls".into(), none.clone(), [401, 200, 200, 200, 200]),
        (get.clone(), "/api/controls?dev=true".into(), none.clone(), [401, 200, 200, 200, 200]),
        (post.clone(), format!("/api/apps/{two}/controls"), json!({ "key": "a", "kind": "switch", "name": "A", "value": true }), [401, 404, 403, 201, 409]),
        (put.clone(), format!("/api/apps/{one}/controls/missing"), json!({ "version": 1, "name": "A", "value": true }), [401, 404, 403, 404, 404]),
        (put.clone(), format!("/api/apps/{two}/controls/a"), json!({ "version": 1, "name": "A", "value": false }), [401, 404, 403, 204, 409]),
        (delete.clone(), format!("/api/apps/{one}/controls/missing"), none.clone(), [401, 404, 403, 404, 404]),
        (get.clone(), format!("/api/apps/{two}/controls/a/history"), none.clone(), [401, 404, 200, 200, 200]),
        (post.clone(), format!("/api/apps/{two}/controls/a/preview"), json!({ "name": "A", "value": true }), [401, 404, 200, 200, 200]),
        (delete.clone(), format!("/api/apps/{two}/controls/a"), none.clone(), [401, 404, 403, 204, 404]),
        (get.clone(), format!("/api/apps/{two}/deleted-controls"), none.clone(), [401, 404, 200, 200, 200]),
        (post.clone(), format!("/api/apps/{two}/controls/a/restore"), none.clone(), [401, 404, 403, 204, 404]),
        (get.clone(), format!("/api/apps/{two}/events"), none.clone(), [401, 404, 200, 200, 200]),
        (post.clone(), format!("/api/apps/{two}/events"), json!({ "names": ["open"] }), [401, 404, 403, 204, 204]),
        (post.clone(), "/api/apps/999/events".into(), json!({ "names": [] }), [401, 404, 403, 404, 404]),
        (put.clone(), format!("/api/apps/{two}/events/open"), json!({ "title": "Opened" }), [401, 404, 403, 204, 204]),
        (delete.clone(), format!("/api/apps/{two}/events/open"), none.clone(), [401, 404, 403, 204, 404]),
        (delete.clone(), format!("/api/apps/{two}/events"), none.clone(), [401, 404, 403, 204, 404]),
        (get.clone(), format!("/api/apps/{two}/fields"), none.clone(), [401, 404, 200, 200, 200]),
        (put.clone(), format!("/api/apps/{two}/fields/format"), json!({ "name": "Format" }), [401, 404, 403, 204, 204]),
        (put.clone(), "/api/apps/999/fields/format".into(), json!({ "name": "Format" }), [401, 404, 403, 404, 404]),
        (delete.clone(), format!("/api/apps/{two}/fields/format"), none.clone(), [401, 404, 403, 204, 404]),
        (get.clone(), format!("/api/reports/field?app={two}&key=format"), none.clone(), [401, 404, 200, 200, 200]),
        (get.clone(), "/api/feedback".into(), none.clone(), [401, 200, 200, 200, 200]),
        (get.clone(), format!("/api/feedback?app={two}"), none.clone(), [401, 404, 200, 200, 200]),
        (get.clone(), "/api/feedback/ratings".into(), none.clone(), [401, 200, 200, 200, 200]),
        (get.clone(), format!("/api/feedback/ratings?app={two}"), none.clone(), [401, 404, 200, 200, 200]),
        (put.clone(), format!("/api/apps/{two}/feedback/{item}"), json!({ "done": true }), [401, 404, 403, 404, 404]),
        (delete.clone(), format!("/api/apps/{two}/feedback/{item}"), none.clone(), [401, 404, 403, 404, 404]),
        (get.clone(), "/api/reports".into(), none.clone(), [401, 200, 200, 200, 200]),
        (get.clone(), format!("/api/reports?app={two}"), none.clone(), [401, 404, 200, 200, 200]),
        (get.clone(), "/api/reports/usage".into(), none.clone(), [401, 200, 200, 200, 200]),
        (get.clone(), format!("/api/reports/usage?app={two}"), none.clone(), [401, 404, 200, 200, 200]),
        (get.clone(), format!("/api/reports/event?app={two}&name=open"), none.clone(), [401, 404, 200, 200, 200]),
        (get.clone(), format!("/api/reports/funnel?app={two}&hours=1&steps=%5B%22a%22,%22b%22%5D"), none.clone(), [401, 404, 200, 200, 200]),
        (get.clone(), format!("/api/reports/devices?app={two}"), none.clone(), [401, 404, 200, 200, 200]),
        (get.clone(), format!("/api/reports/places?app={two}"), none.clone(), [401, 404, 200, 200, 200]),
        (get.clone(), format!("/api/people?app={two}"), none.clone(), [401, 404, 200, 200, 200]),
        (get.clone(), format!("/api/apps/{two}/people/{item}"), none.clone(), [401, 404, 404, 404, 404]),
        (get.clone(), format!("/api/apps/{two}/people/{item}/export"), none.clone(), [401, 404, 403, 404, 404]),
        (delete.clone(), format!("/api/apps/{two}/people/{item}"), json!({ "confirm": "x" }), [401, 404, 403, 400, 400]),
        (put.clone(), format!("/api/apps/{two}"), json!({ "name": "Two", "platforms": ["web"], "location_detail": "city", "shares_accounts": false }), [401, 404, 403, 204, 204]),
        (get.clone(), format!("/api/apps/{two}/privacy"), none.clone(), [401, 404, 200, 200, 200]),
        (put.clone(), format!("/api/apps/{two}/privacy"), json!({ "anonymous": false }), [401, 404, 403, 204, 204]),
        (post.clone(), format!("/api/apps/{two}/server-key"), none.clone(), [401, 404, 403, 201, 201]),
        (delete.clone(), format!("/api/apps/{two}/server-key"), none.clone(), [401, 404, 403, 204, 404]),
        (get.clone(), "/api/overdue-deletions".into(), none.clone(), [401, 200, 200, 200, 200]),
        (get.clone(), "/v1/people?user=a".into(), none.clone(), [401; 5]), // a session is worth nothing here
        (delete.clone(), "/v1/people?user=a".into(), none.clone(), [401; 5]),
        (get.clone(), format!("/api/apps/{two}/size"), none.clone(), [401, 403, 403, 403, 200]),
        (delete.clone(), format!("/api/apps/{two}"), json!({ "confirm": "not its name" }), [401, 403, 403, 403, 400]),
        (post.clone(), "/api/sign-up".into(), json!({ "email": "b@x.example", "password": PASSWORD }), [409; 5]),
        (post.clone(), "/api/team".into(), json!({ "email": "made@x.example", "role": "viewer" }), [401, 403, 403, 403, 201]),
        (get.clone(), "/api/team".into(), none.clone(), [401, 403, 403, 403, 200]),
        (post.clone(), "/api/team/invites".into(), json!({ "email": "new@x.example", "role": "owner" }), [401, 403, 403, 403, 201]),
        (delete.clone(), "/api/team/invites/999".into(), none.clone(), [401, 403, 403, 403, 404]),
        (put.clone(), "/api/team/999".into(), json!({ "role": "owner" }), [401, 403, 403, 403, 404]),
        (delete.clone(), "/api/team/999".into(), none.clone(), [401, 403, 403, 403, 404]),
        (post.clone(), "/api/team/999/new-link".into(), none.clone(), [401, 403, 403, 403, 404]),
        (get.clone(), "/api/audit".into(), none.clone(), [401, 403, 403, 403, 200]),
        (get.clone(), "/api/channels".into(), none.clone(), [401, 403, 403, 403, 200]),
        (post.clone(), "/api/channels".into(), json!({ "name": "A", "config": { "kind": "discord", "url": "https://x.example" } }), [401, 403, 403, 403, 400]),
        (put.clone(), format!("/api/channels/{item}"), json!({ "paused": true }), [401, 403, 403, 403, 404]),
        (post.clone(), format!("/api/channels/{item}/test"), none.clone(), [401, 403, 403, 403, 404]),
        (delete.clone(), format!("/api/channels/{item}"), none.clone(), [401, 403, 403, 403, 404]),
        (post.clone(), "/api/providers".into(), json!({ "kind": "github", "client_id": "a", "client_secret": "b" }), [401, 403, 403, 403, 201]),
        (put.clone(), "/api/providers/999".into(), json!({ "client_secret": "b" }), [401, 403, 403, 403, 404]),
        (delete.clone(), "/api/providers/999".into(), none.clone(), [401, 403, 403, 403, 404]),
        (post.clone(), "/api/me/providers/999".into(), none.clone(), [401, 404, 404, 404, 404]),
        (delete.clone(), "/api/me/providers/999".into(), none.clone(), [401, 404, 404, 404, 404]),
        (post.clone(), "/api/sign-in/code".into(), json!({ "code": "123456" }), [401; 5]),
        (post.clone(), "/api/me/second-factor".into(), none.clone(), [401, 200, 200, 200, 200]),
        (put.clone(), "/api/me/second-factor".into(), json!({ "password": "wrong", "code": "123456" }), [401, 400, 400, 400, 400]),
        (delete.clone(), "/api/me/second-factor".into(), json!({ "password": "wrong", "code": "123456" }), [401, 400, 400, 400, 400]),
        (post.clone(), "/api/me/second-factor/recovery-codes".into(), json!({ "password": "wrong", "code": "123456" }), [401, 400, 400, 400, 400]),
        (delete.clone(), "/api/team/999/second-factor".into(), none.clone(), [401, 403, 403, 403, 404]),
        (put.clone(), "/api/me/password".into(), json!({ "new": "short" }), [401, 400, 400, 400, 400]),
    ];
    for (method, path, body, expected) in table {
        let mut got = [0; 5];
        for (i, person) in people.iter_mut().enumerate() { got[i] = person.status(method.clone(), &path, body.clone()).await; }
        assert_eq!(got, expected, "{method} {path}");
    }
    let seen = people[1].get("/api/apps").await;
    assert_eq!(seen.as_array().unwrap().iter().map(|a| a["id"].as_i64().unwrap()).collect::<Vec<_>>(), [one], "the other app is not listed");
    s.stop().await;
}

#[tokio::test]
async fn a_key_of_another_app_cannot_be_revoked() {
    let s = Server::start().await;
    let mut owner = s.owner().await;
    let app = json!({ "name": "A", "platforms": ["web"] });
    let (one, two) = (owner.json(Method::POST, "/api/apps", app.clone()).await, owner.json(Method::POST, "/api/apps", app).await);
    let mut editor = s.member(&mut owner, json!({ "apps": { one["id"].to_string(): "editor" } })).await;
    assert_eq!(editor.status(Method::DELETE, &format!("/api/apps/{}/keys/{}", one["id"], two["key"].as_str().unwrap()), Value::Null).await, 404);
    assert_eq!(editor.status(Method::DELETE, &format!("/api/apps/{}/keys/{}", one["id"], one["key"].as_str().unwrap()), Value::Null).await, 204);
    assert_eq!(dwell_server::apps::keys(&s.pg).await.unwrap().into_keys().collect::<Vec<_>>(), [two["key"].as_str().unwrap()]);
    s.stop().await;
}

#[tokio::test]
async fn a_changed_role_counts_at_once_and_an_owner_always_stays() {
    let s = Server::start().await;
    let mut owner = s.owner().await;
    let mut other = s.member(&mut owner, json!({ "role": "owner" })).await;
    let (a, b) = (owner.id().await, other.id().await);
    // Both owners remove each other at the same moment. One must stay.
    let (mut x, mut y) = (owner.clone(), other.clone());
    let (path_a, path_b) = (format!("/api/team/{a}"), format!("/api/team/{b}"));
    let _ = tokio::join!(x.status(Method::DELETE, &path_b, Value::Null), y.status(Method::DELETE, &path_a, Value::Null));
    let owners: i64 = sqlx::query_scalar("SELECT count(*) FROM team_member WHERE role = 'owner'").fetch_one(&s.pg).await.unwrap();
    assert_eq!(owners, 1);

    let mut last = if owner.status(Method::GET, "/api/me", Value::Null).await == 200 { owner } else { other };
    let id = last.id().await;
    assert_eq!(last.status(Method::DELETE, &format!("/api/team/{id}"), Value::Null).await, 409);
    assert_eq!(last.status(Method::PUT, &format!("/api/team/{id}"), json!({ "role": "viewer" })).await, 409);

    let mut editor = s.member(&mut last, json!({ "role": "editor" })).await;
    let editor_id = editor.id().await;
    for bad in [json!({}), json!({ "role": "admin" }), json!({ "apps": { "999": "viewer" } })] { assert!([400, 422].contains(&last.status(Method::PUT, &format!("/api/team/{editor_id}"), bad.clone()).await), "{bad}"); }
    assert_eq!(last.status(Method::PUT, &format!("/api/team/{editor_id}"), json!({ "role": "owner" })).await, 204);
    assert_eq!(editor.status(Method::GET, "/api/team", Value::Null).await, 200);
    assert_eq!(last.status(Method::DELETE, &format!("/api/team/{editor_id}"), Value::Null).await, 204);
    assert_eq!(editor.status(Method::GET, "/api/me", Value::Null).await, 401);
    s.stop().await;
}

#[tokio::test]
async fn other_websites_cannot_use_the_cookie() {
    let s = Server::start().await;
    let mut owner = s.owner().await;
    for origin in [None, Some("https://evil.example"), Some("https://dwell.test.evil.example"), Some("http://dwell.test"), Some("null")] {
        owner.origin = origin.map(Into::into);
        assert_eq!(owner.status(Method::POST, "/api/apps", json!({ "name": "A", "platforms": ["web"] })).await, 403, "{origin:?}");
    }
    s.stop().await;
}
