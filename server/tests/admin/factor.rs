//! The second factor: codes of an authenticator app and recovery codes.
use crate::setup::*;
use dwell_server::{admin::{invite_owner, reset_second_factor}, totp};
use reqwest::Method;
use serde_json::{Value, json};

/// The code of the app `later` steps from now. It is valid from one step before to one step after.
fn code(secret: &str, later: i64) -> String { totp::code(&totp::from_base32(secret).unwrap(), totp::step(chrono::Utc::now().timestamp()) + later) }

/// Returns the secret and the recovery codes.
pub async fn turn_on(s: &Server, b: &mut Browser) -> (String, Vec<String>) {
    let secret = b.json(Method::POST, "/api/me/second-factor", Value::Null).await["secret"].as_str().unwrap().to_owned();
    let made = b.json(Method::PUT, "/api/me/second-factor", json!({ "password": PASSWORD, "code": code(&secret, 0) })).await;
    time_passes(s).await;
    (secret, made["recovery_codes"].as_array().unwrap().iter().map(|c| c.as_str().unwrap().to_owned()).collect())
}

/// As if the last code was used long ago.
async fn time_passes(s: &Server) { sqlx::query("UPDATE second_factor SET last_step = 0").execute(&s.pg).await.unwrap(); }

async fn email(b: &mut Browser) -> String { b.get("/api/me").await["member"]["email"].as_str().unwrap().to_owned() }

/// A browser after the right password, before the code.
async fn step(s: &Server, email: &str) -> Browser {
    let mut b = s.browser();
    let answer = b.send(Method::POST, "/api/sign-in", json!({ "email": email, "password": PASSWORD })).await;
    assert_eq!((answer.status().as_u16(), answer.json::<Value>().await.unwrap()), (200, json!({ "second_factor": true })));
    b
}
async fn enter(b: &mut Browser, code: &str) -> u16 { b.status(Method::POST, "/api/sign-in/code", json!({ "code": code })).await }
async fn signed_in(b: &mut Browser) -> bool { b.status(Method::GET, "/api/me", Value::Null).await == 200 }

#[tokio::test]
async fn turning_it_on_needs_the_password_and_a_code() {
    let s = Server::start().await;
    let mut b = s.owner().await;
    let email = email(&mut b).await;
    let mut elsewhere = s.browser();
    assert_eq!(elsewhere.status(Method::POST, "/api/sign-in", json!({ "email": email, "password": PASSWORD })).await, 204, "without it the password is enough");
    let path = "/api/me/second-factor";
    assert_eq!(b.status(Method::PUT, path, json!({ "password": PASSWORD, "code": "123456" })).await, 409, "nothing was begun");

    let made = b.json(Method::POST, path, Value::Null).await;
    let secret = made["secret"].as_str().unwrap().to_owned();
    assert_eq!(totp::from_base32(&secret).unwrap().len(), 20);
    assert_eq!(made["link"], format!("otpauth://totp/Dwell:{email}?secret={secret}&issuer=Dwell"));
    assert!(made["qr"]["size"].as_i64().unwrap() > 20 && made["qr"]["path"].as_str().unwrap().starts_with("M0 0h1v1h-1z"));
    assert_eq!(b.status(Method::PUT, path, json!({ "password": "wrong", "code": code(&secret, 0) })).await, 400);
    assert_eq!(b.status(Method::PUT, path, json!({ "password": PASSWORD, "code": code(&secret, 5) })).await, 400);
    assert_eq!(b.status(Method::PUT, path, json!({ "code": code(&secret, 0) })).await, 422);
    assert_eq!(b.get("/api/me").await["second_factor"], false);
    assert_eq!(s.browser().status(Method::POST, "/api/sign-in", json!({ "email": email, "password": PASSWORD })).await, 204, "a setup that was not finished asks nobody for a code");

    let old = b.clone();
    let codes = b.json(Method::PUT, path, json!({ "password": PASSWORD, "code": code(&secret, 0) })).await;
    assert_eq!(codes["recovery_codes"].as_array().unwrap().len(), 10);
    let me = b.get("/api/me").await;
    assert_eq!((&me["second_factor"], &me["recovery_codes"]), (&json!(true), &json!(10)));
    assert!(!signed_in(&mut elsewhere).await && !signed_in(&mut old.clone()).await, "all older sessions end");
    assert_eq!(b.status(Method::POST, path, Value::Null).await, 409, "a new secret needs it to be off first");
    assert_eq!(enter(&mut step(&s, &email).await, &code(&secret, 0)).await, 400, "the code that turned it on is used");

    let stored: String = sqlx::query_scalar("SELECT (SELECT string_agg(f::text, '') FROM second_factor f) || (SELECT string_agg(r::text, '') FROM recovery_code r)").fetch_one(&s.pg).await.unwrap();
    let hex = |text: &str| text.bytes().map(|b| format!("{b:02x}")).collect::<String>();
    let first = codes["recovery_codes"][0].as_str().unwrap();
    for readable in [&secret, first, &first.replace('-', "")] { assert!(!stored.contains(readable) && !stored.contains(&hex(readable)), "{readable}"); }
    for path in ["/api/me", "/api/team", "/api/audit"] { let text = b.get(path).await.to_string(); assert!(!text.contains(&secret) && !text.contains(first), "{path}"); }
    s.stop().await;
}

#[tokio::test]
async fn the_password_alone_opens_nothing() {
    let s = Server::start().await;
    let mut member = s.owner().await;
    let email = email(&mut member).await;
    let (secret, _) = turn_on(&s, &mut member).await;

    let wrong = s.browser().send(Method::POST, "/api/sign-in", json!({ "email": email, "password": "wrong wrong wrong" })).await;
    let nobody = s.browser().send(Method::POST, "/api/sign-in", json!({ "email": "nobody@x.example", "password": PASSWORD })).await;
    assert!(wrong.headers().get("set-cookie").is_none());
    assert_eq!((wrong.status().as_u16(), wrong.text().await.unwrap()), (nobody.status().as_u16(), nobody.text().await.unwrap()), "a wrong password does not tell that there is a second factor");

    let mut b = step(&s, &email).await;
    assert_eq!(b.cookies.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>(), ["__Host-dwell-code"]);
    for path in ["/api/me", "/api/apps", "/api/team", "/api/feedback"] { assert_eq!(b.status(Method::GET, path, Value::Null).await, 401, "{path}"); }
    for (method, path) in [(Method::PUT, "/api/me/password"), (Method::DELETE, "/api/me/second-factor"), (Method::POST, "/api/me/second-factor")] { assert_eq!(b.status(method, path, json!({ "password": PASSWORD, "new": PASSWORD, "code": "1" })).await, 401, "{path}"); }
    assert_eq!(b.send(Method::GET, "/", Value::Null).await.headers()["location"], "/sign-in/");
    // Its token is not a session, also not under the name of one.
    let mut other = b.clone();
    other.cookies[0].0 = "__Host-dwell".into();
    assert!(!signed_in(&mut other).await);

    assert_eq!(enter(&mut b, "000").await, 400);
    let before = b.clone();
    assert_eq!(enter(&mut b, &format!(" {} ", code(&secret, 0))).await, 204);
    assert!(signed_in(&mut b).await);
    assert_eq!(b.cookies.len(), 1, "the step is gone");
    time_passes(&s).await;
    assert_eq!(enter(&mut before.clone(), &code(&secret, 0)).await, 401, "a step works once");

    let mut late = step(&s, &email).await;
    sqlx::query("UPDATE sign_in_step SET expires_at = now()").execute(&s.pg).await.unwrap();
    assert_eq!(enter(&mut late, &code(&secret, 0)).await, 401);
    // A step from before a new password is worth nothing after it.
    let mut old = step(&s, &email).await;
    assert_eq!(b.status(Method::PUT, "/api/me/password", json!({ "old": PASSWORD, "new": "another long password" })).await, 204);
    assert_eq!(enter(&mut old, &code(&secret, 0)).await, 401);
    s.stop().await;
}

#[tokio::test]
async fn a_code_works_once_also_at_the_same_moment() {
    let s = Server::start().await;
    let mut member = s.owner().await;
    let email = email(&mut member).await;
    let (secret, recovery) = turn_on(&s, &mut member).await;
    for given in [code(&secret, 0), recovery[0].clone()] {
        let (mut a, mut b, mut c) = (step(&s, &email).await, step(&s, &email).await, step(&s, &email).await);
        let got = tokio::join!(enter(&mut a, &given), enter(&mut b, &given), enter(&mut c, &given));
        let mut got = [got.0, got.1, got.2];
        got.sort();
        assert_eq!(got, [204, 400, 400], "{given}");
    }
    assert_eq!(enter(&mut step(&s, &email).await, &code(&secret, -1)).await, 400, "an earlier code does not come back");
    s.stop().await;
}

#[tokio::test]
async fn guessing_codes_is_stopped_across_steps_and_copies() {
    let s = Server::start().await;
    let mut member = s.owner().await;
    let email = email(&mut member).await;
    let (secret, recovery) = turn_on(&s, &mut member).await;
    // Two copies of the service on the same databases, and a new step for each guess.
    let copy = s.copy().await;
    for i in 0..10 { assert_eq!(enter(&mut step(if i % 2 == 0 { &s } else { &copy }, &email).await, "wrong").await, 400, "{i}"); }
    for given in [code(&secret, 0), recovery[0].clone()] { for server in [&s, &copy] { assert_eq!(enter(&mut step(server, &email).await, &given).await, 429, "also a right one"); } }
    assert_eq!(member.status(Method::DELETE, "/api/me/second-factor", json!({ "password": PASSWORD, "code": code(&secret, 0) })).await, 429, "the account page is no second chance");
    drop(copy);
    s.stop().await;
}

#[tokio::test]
async fn recovery_codes_work_once_and_can_be_made_again() {
    let s = Server::start().await;
    let mut member = s.owner().await;
    let email = email(&mut member).await;
    let (secret, first) = turn_on(&s, &mut member).await;
    assert_eq!(enter(&mut step(&s, &email).await, &first[0].to_uppercase().replace('-', " ")).await, 204);
    assert_eq!(enter(&mut step(&s, &email).await, &first[0]).await, 400);
    assert_eq!(member.get("/api/me").await["recovery_codes"], 9);
    assert_eq!(member.get("/api/audit").await[0]["action"], "second-factor.recovery");

    let path = "/api/me/second-factor/recovery-codes";
    assert_eq!(member.status(Method::POST, path, json!({ "password": "wrong", "code": code(&secret, 0) })).await, 400);
    assert_eq!(member.status(Method::POST, path, json!({ "password": PASSWORD, "code": "wrong" })).await, 400);
    let made = member.json(Method::POST, path, json!({ "password": PASSWORD, "code": code(&secret, 0) })).await;
    let new = made["recovery_codes"].as_array().unwrap();
    assert_eq!((new.len(), member.get("/api/me").await["recovery_codes"].as_i64().unwrap()), (10, 10));
    assert_eq!(enter(&mut step(&s, &email).await, &first[1]).await, 400, "the old ones stop");
    assert_eq!(enter(&mut step(&s, &email).await, new[1].as_str().unwrap()).await, 204);
    // Of one person they do not help another.
    let mut other = s.member(&mut member, json!({ "role": "viewer" })).await;
    let address = self::email(&mut other).await;
    turn_on(&s, &mut other).await;
    assert_eq!(enter(&mut step(&s, &address).await, new[2].as_str().unwrap()).await, 400);
    // Somebody with access to the database gives another person their own secret. It does not open.
    sqlx::query("UPDATE second_factor SET secret = (SELECT secret FROM second_factor WHERE member_id = $1)").bind(member.id().await as i32).execute(&s.pg).await.unwrap();
    assert_eq!(enter(&mut step(&s, &address).await, &code(&secret, 0)).await, 500);
    s.stop().await;
}

#[tokio::test]
async fn turning_it_off_needs_the_password_and_a_code() {
    let s = Server::start().await;
    let mut member = s.owner().await;
    let email = email(&mut member).await;
    let (secret, recovery) = turn_on(&s, &mut member).await;
    let path = "/api/me/second-factor";
    for bad in [json!({ "password": "wrong", "code": code(&secret, 0) }), json!({ "password": PASSWORD, "code": "wrong" })] { assert_eq!(member.status(Method::DELETE, path, bad).await, 400); }
    let mut waiting = step(&s, &email).await;
    assert_eq!(member.status(Method::DELETE, path, json!({ "password": PASSWORD, "code": code(&secret, 0) })).await, 204);
    assert_eq!(member.status(Method::DELETE, path, json!({ "password": PASSWORD, "code": code(&secret, 1) })).await, 409);
    assert_eq!(enter(&mut waiting, &recovery[0]).await, 401);
    assert_eq!(s.browser().status(Method::POST, "/api/sign-in", json!({ "email": email, "password": PASSWORD })).await, 204);
    // Without the phone: one recovery code to sign in, another to turn it off.
    let (_, recovery) = turn_on(&s, &mut member).await;
    assert_eq!(member.status(Method::DELETE, path, json!({ "password": PASSWORD, "code": recovery[1] })).await, 204);
    s.stop().await;
}

#[tokio::test]
async fn an_owner_resets_it_for_a_member() {
    let s = Server::start().await;
    let mut owner = s.owner().await;
    let mut member = s.member(&mut owner, json!({ "role": "viewer" })).await;
    let (id, email, owner_id) = (member.id().await, email(&mut member).await, owner.id().await);
    let path = format!("/api/team/{id}/second-factor");
    assert_eq!(owner.status(Method::DELETE, &path, Value::Null).await, 404, "it is off");
    turn_on(&s, &mut member).await;
    let listed = |team: Value| team["members"].as_array().unwrap().iter().find(|m| m["id"] == id).unwrap()["second_factor"].clone();
    assert_eq!(listed(owner.get("/api/team").await), true);
    assert_eq!(member.status(Method::DELETE, &path, Value::Null).await, 403);
    let mut waiting = step(&s, &email).await;
    assert_eq!(owner.status(Method::DELETE, &path, Value::Null).await, 204);
    assert!(!signed_in(&mut member).await && signed_in(&mut owner).await);
    assert_eq!(enter(&mut waiting, "123456").await, 401);
    assert_eq!(listed(owner.get("/api/team").await), false);
    let entry = owner.get("/api/audit").await[0].clone();
    assert_eq!((&entry["action"], &entry["member"], &entry["details"]), (&json!("second-factor.reset"), &json!(owner_id), &json!({ "member": id })));
    assert_eq!(s.browser().status(Method::POST, "/api/sign-in", json!({ "email": email, "password": PASSWORD })).await, 204);

    turn_on(&s, &mut owner).await;
    assert_eq!(owner.status(Method::DELETE, &format!("/api/team/{owner_id}/second-factor"), Value::Null).await, 409, "not for oneself: a session alone must not turn it off");
    s.stop().await;
}

#[tokio::test]
async fn the_command_line_helps_the_last_owner() {
    let s = Server::start().await;
    let mut owner = s.owner().await;
    let email = email(&mut owner).await;
    assert!(reset_second_factor(&s.pg, &email).await.is_err() && reset_second_factor(&s.pg, "nobody@x.example").await.is_err());
    let (secret, _) = turn_on(&s, &mut owner).await;

    // A link replaces the password, also one from the command line. It does not replace the code.
    let link = invite_owner(&s.pg, URL, &email).await.unwrap();
    let mut b = s.browser();
    assert_eq!(b.json(Method::POST, "/api/invites/accept", json!({ "token": token(&link), "password": PASSWORD })).await["second_factor"], true);
    assert!(!signed_in(&mut b).await && !signed_in(&mut owner).await);
    assert_eq!(enter(&mut b, &code(&secret, 0)).await, 204);
    assert!(signed_in(&mut b).await);

    reset_second_factor(&s.pg, &email.to_uppercase()).await.unwrap();
    assert!(!signed_in(&mut b).await);
    assert_eq!(b.status(Method::POST, "/api/sign-in", json!({ "email": email, "password": PASSWORD })).await, 204);
    assert_eq!(b.get("/api/audit").await[0]["action"], "second-factor.command-line");
    s.stop().await;
}

#[tokio::test]
async fn a_password_from_an_owner_comes_first() {
    let s = Server::start().await;
    let mut owner = s.owner().await;
    let made = owner.json(Method::POST, "/api/team", json!({ "email": "new@x.example", "role": "viewer" })).await;
    let mut new = s.browser();
    assert_eq!(new.status(Method::POST, "/api/sign-in", json!({ "email": "new@x.example", "password": made["password"] })).await, 204);
    assert_eq!(new.status(Method::POST, "/api/me/second-factor", Value::Null).await, 403, "the owner still knows the password");
    s.stop().await;
}
