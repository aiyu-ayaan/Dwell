use crate::setup::*;
use dwell_server::admin::invite_owner;
use reqwest::Method;
use serde_json::{Value, json};

async fn sign_in(b: &mut Browser, email: &str, password: &str) -> u16 { b.status(Method::POST, "/api/sign-in", json!({ "email": email, "password": password })).await }

#[tokio::test]
async fn an_invite_works_once_and_only_with_a_good_password() {
    let s = Server::start().await;
    let mut owner = s.owner().await;
    let email = format!("{}@X.example", uuid::Uuid::new_v4());
    let made = owner.json(Method::POST, "/api/team/invites", json!({ "email": email, "role": "viewer" })).await;
    let token = token(made["link"].as_str().unwrap()).to_owned();
    let mut b = s.browser();
    let mut accept = async |token: &str, password: &str| b.status(Method::POST, "/api/invites/accept", json!({ "token": token, "name": "Ada", "password": password })).await;
    assert_eq!(accept(&token, "too short").await, 400);
    assert_eq!(accept("wrong", PASSWORD).await, 400);
    assert_eq!(accept(&token, PASSWORD).await, 204);
    assert_eq!(accept(&token, PASSWORD).await, 400);
    let mut again = s.browser();
    assert_eq!(sign_in(&mut again, &email.to_uppercase(), PASSWORD).await, 204);
    assert_eq!(again.get("/api/me").await["member"]["role"], "viewer");
    assert_eq!(owner.status(Method::POST, "/api/team/invites", json!({ "email": email.to_lowercase(), "role": "viewer" })).await, 409);

    let old = owner.json(Method::POST, "/api/team/invites", json!({ "email": "late@x.example", "role": "viewer" })).await;
    sqlx::query("UPDATE invite SET expires_at = now()").execute(&s.pg).await.unwrap();
    assert_eq!(s.browser().status(Method::POST, "/api/invites/accept", json!({ "token": crate::setup::token(old["link"].as_str().unwrap()), "password": PASSWORD })).await, 400);
    s.stop().await;
}

#[tokio::test]
async fn guessing_is_stopped() {
    let s = Server::start().await;
    let email = format!("{}@x.example", uuid::Uuid::new_v4());
    let link = invite_owner(&s.pg, URL, &email).await.unwrap();
    s.join(&link).await;
    let mut b = s.browser();
    for _ in 0..10 { assert_eq!(sign_in(&mut b, &email, "wrong wrong wrong").await, 400); }
    assert_eq!(sign_in(&mut b, &email, PASSWORD).await, 429, "also the right password");
    // Unknown people get the same answers, so nobody learns who is in the team.
    let nobody = format!("{}@x.example", uuid::Uuid::new_v4());
    for _ in 0..10 { assert_eq!(sign_in(&mut b, &nobody, PASSWORD).await, 400); }
    assert_eq!(sign_in(&mut b, &nobody, PASSWORD).await, 429);
    s.stop().await;
}

#[tokio::test]
async fn a_new_password_or_link_ends_the_other_sessions() {
    let s = Server::start().await;
    let mut owner = s.owner().await;
    let mut first = s.member(&mut owner, json!({ "role": "viewer" })).await;
    let me = first.get("/api/me").await;
    let (id, email) = (me["member"]["id"].clone(), me["member"]["email"].as_str().unwrap().to_owned());
    let mut second = s.browser();
    assert_eq!(sign_in(&mut second, &email, PASSWORD).await, 204);
    let new = "another long password";
    assert_eq!(first.status(Method::PUT, "/api/me/password", json!({ "old": "wrong", "new": new })).await, 400);
    assert_eq!(first.status(Method::PUT, "/api/me/password", json!({ "new": new })).await, 400);
    assert_eq!(first.status(Method::PUT, "/api/me/password", json!({ "old": PASSWORD, "new": new })).await, 204);
    assert_eq!((first.status(Method::GET, "/api/me", Value::Null).await, second.status(Method::GET, "/api/me", Value::Null).await), (200, 401));

    let link = owner.json(Method::POST, &format!("/api/team/{id}/new-link"), Value::Null).await;
    let mut back = s.join(link["link"].as_str().unwrap()).await;
    assert_eq!(back.id().await, id.as_i64().unwrap());
    assert_eq!(first.status(Method::GET, "/api/me", Value::Null).await, 401);

    let stolen = back.clone();
    assert_eq!(back.status(Method::POST, "/api/sign-out", Value::Null).await, 204);
    assert_eq!(stolen.clone().status(Method::GET, "/api/me", Value::Null).await, 401, "signing out ends the session on the server");
    s.stop().await;
}

#[tokio::test]
async fn sessions_run_out_and_nothing_readable_is_stored() {
    let s = Server::start().await;
    let mut owner = s.owner().await;
    let cookie = owner.cookies[0].1.clone();
    let stored: String = sqlx::query_scalar("SELECT string_agg(t::text, '') || (SELECT string_agg(m::text, '') FROM team_member m) FROM session t").fetch_one(&s.pg).await.unwrap();
    assert!(!stored.contains(&cookie) && !stored.contains(PASSWORD) && stored.contains("$argon2id$"));
    sqlx::query("UPDATE session SET last_used = now() - interval '8 days'").execute(&s.pg).await.unwrap();
    assert_eq!(owner.status(Method::GET, "/api/me", Value::Null).await, 401);
    sqlx::query("UPDATE session SET last_used = now(), created_at = now() - interval '31 days'").execute(&s.pg).await.unwrap();
    assert_eq!(owner.status(Method::GET, "/api/me", Value::Null).await, 401);
    s.stop().await;
}
