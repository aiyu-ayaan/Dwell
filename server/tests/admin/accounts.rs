//! The first person signs up. Everybody else is added by an owner.
use crate::setup::*;
use reqwest::Method;
use serde_json::{Value, json};

#[tokio::test]
async fn only_the_first_person_can_sign_up() {
    let s = Server::start().await;
    let form = |n: usize| json!({ "email": format!("{n}@x.example"), "name": "N", "password": PASSWORD });
    let place = |r: reqwest::Response| r.headers().get("location").map(|l| l.to_str().unwrap().to_owned());
    assert_eq!(place(s.browser().send(Method::GET, "/sign-in/", Value::Null).await).as_deref(), Some("/sign-up/"));
    assert_eq!(s.browser().status(Method::GET, "/sign-up/", Value::Null).await, 200);
    assert_eq!(s.browser().status(Method::POST, "/api/sign-up", json!({ "email": "a@x.example", "password": "short" })).await, 400);

    // Five at the same moment. One becomes the owner.
    let mut browsers: Vec<_> = (0..5).map(|_| s.browser()).collect();
    let [a, b, c, d, e] = &mut browsers[..] else { unreachable!() };
    let got = tokio::join!(a.status(Method::POST, "/api/sign-up", form(0)), b.status(Method::POST, "/api/sign-up", form(1)), c.status(Method::POST, "/api/sign-up", form(2)), d.status(Method::POST, "/api/sign-up", form(3)), e.status(Method::POST, "/api/sign-up", form(4)));
    let mut got = [got.0, got.1, got.2, got.3, got.4];
    let first = got.iter().position(|s| *s == 204).unwrap();
    got.sort();
    assert_eq!(got, [204, 409, 409, 409, 409]);
    assert_eq!(browsers[first].get("/api/me").await["member"]["role"], "owner");
    assert_eq!(place(s.browser().send(Method::GET, "/sign-up/", Value::Null).await).as_deref(), Some("/sign-in/"));
    assert_eq!(s.browser().status(Method::GET, "/sign-in/", Value::Null).await, 200);
    s.stop().await;
}

#[tokio::test]
async fn a_password_from_an_owner_opens_nothing_but_the_choice_of_an_own_one() {
    let s = Server::start().await;
    let mut owner = s.owner().await;
    let made = owner.json(Method::POST, "/api/team", json!({ "email": "new@x.example", "name": "New", "role": "viewer" })).await;
    let given = made["password"].as_str().unwrap().to_owned();
    assert_eq!(owner.status(Method::POST, "/api/team", json!({ "email": "NEW@x.example", "role": "viewer" })).await, 409);

    let mut new = s.browser();
    assert_eq!(new.status(Method::POST, "/api/sign-in", json!({ "email": "new@x.example", "password": given })).await, 204);
    assert_eq!(new.get("/api/me").await["member"]["must_change_password"], true);
    for path in ["/api/apps", "/api/feedback", "/api/controls"] { assert_eq!(new.status(Method::GET, path, Value::Null).await, 403, "{path}"); }
    for path in ["/", "/reports/"] { assert_eq!(new.send(Method::GET, path, Value::Null).await.headers()["location"], "/new-password/", "{path}"); }
    assert_eq!(new.status(Method::PUT, "/api/me/password", json!({ "new": given })).await, 400, "the same password");
    assert_eq!(new.status(Method::PUT, "/api/me/password", json!({ "new": PASSWORD })).await, 204);
    assert_eq!(new.status(Method::GET, "/api/apps", Value::Null).await, 200);
    assert_eq!(new.status(Method::PUT, "/api/me/password", json!({ "new": "another long password" })).await, 400, "from now on the old one is asked for");
    assert_eq!(s.browser().status(Method::POST, "/api/sign-in", json!({ "email": "new@x.example", "password": given })).await, 400);
    s.stop().await;
}

#[tokio::test]
async fn an_owner_from_the_command_line() {
    let s = Server::start().await;
    dwell_server::admin::create_owner(&s.pg, "first@x.example", "8 signs!").await.unwrap();
    assert!(dwell_server::admin::create_owner(&s.pg, "First@x.example", "8 signs!").await.is_err());
    let mut b = s.browser();
    assert_eq!(b.status(Method::POST, "/api/sign-in", json!({ "email": "first@x.example", "password": "8 signs!" })).await, 204);
    assert_eq!(b.get("/api/me").await["member"]["role"], "owner");
    s.stop().await;
}
