//! Signs in through a small copy of another service, with OpenID Connect and with GitHub's own way.
use crate::setup::*;
use axum::{Form, Json, Router, extract::State, http::HeaderMap, routing::{get, post}};
use dwell_server::secret;
use reqwest::{Method, Url};
use serde_json::{Value, json};
use std::{collections::HashMap, sync::{Arc, Mutex}};

/// What the service knows about each code: who, and the nonce and challenge of the attempt.
type Codes = Arc<Mutex<HashMap<String, (String, String, String)>>>;
struct Service { url: String, codes: Codes }

impl Service {
    async fn start() -> Self {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let codes = Codes::default();
        let discovery = json!({ "issuer": url, "authorization_endpoint": format!("{url}/authorize"), "token_endpoint": format!("{url}/token") });
        let issuer = url.clone();
        let token = async move |State(codes): State<Codes>, Form(form): Form<HashMap<String, String>>| {
            let Some((who, nonce, challenge)) = codes.lock().unwrap().remove(&form["code"]) else { return Json(json!({ "error": "bad code" })) };
            if form["client_secret"] != "s3cret" || secret::base64_url(&secret::hash(&form["code_verifier"])) != challenge { return Json(json!({ "error": "refused" })) }
            let claims = json!({ "iss": issuer, "sub": who, "aud": "us", "exp": chrono::Utc::now().timestamp() + 60, "nonce": nonce, "name": who });
            Json(json!({ "access_token": who, "id_token": format!("x.{}.x", secret::base64_url(claims.to_string().as_bytes())) }))
        };
        let user = async |headers: HeaderMap| { let who = headers["authorization"].to_str().unwrap().replace("Bearer ", ""); Json(json!({ "id": who.len(), "login": who, "name": null })) };
        let routes = Router::new().route("/.well-known/openid-configuration", get(async move || Json(discovery)))
            .route("/token", post(token.clone())).route("/login/oauth/access_token", post(token)).route("/api/v3/user", get(user)).with_state(codes.clone());
        tokio::spawn(async move { axum::serve(listener, routes).await });
        Self { url, codes }
    }

    /// The person agrees at the service. Returns the way back.
    fn agree(&self, go: &Value, who: &str) -> String {
        let url = Url::parse(go["url"].as_str().unwrap()).unwrap();
        assert!(url.as_str().starts_with(&self.url));
        let q: HashMap<_, _> = url.query_pairs().into_owned().collect();
        assert_eq!((q["client_id"].as_str(), q["code_challenge_method"].as_str()), ("us", "S256"));
        let code = uuid::Uuid::new_v4().to_string();
        self.codes.lock().unwrap().insert(code.clone(), (who.into(), q["nonce"].clone(), q["code_challenge"].clone()));
        format!("{}?code={code}&state={}", q["redirect_uri"].strip_prefix(URL).unwrap(), q["state"])
    }
}

async fn back(b: &mut Browser, path: &str) -> String {
    let response = b.send(Method::GET, path, Value::Null).await;
    assert_eq!(response.status(), 303);
    response.headers()["location"].to_str().unwrap().strip_prefix(URL).unwrap().to_owned()
}
async fn sign_in(b: &mut Browser, service: &Service, id: &Value, form: Value, who: &str) -> String {
    let go = b.json(Method::POST, &format!("/api/sign-in/{id}/start"), form).await;
    back(b, &service.agree(&go, who)).await
}
async fn add(owner: &mut Browser, service: &Service, kind: &str) -> Value {
    owner.json(Method::POST, "/api/providers", json!({ "kind": kind, "issuer": service.url, "client_id": "us", "client_secret": "s3cret" })).await["id"].clone()
}

#[tokio::test]
async fn join_with_an_invite_then_sign_in() {
    let (s, service) = (Server::start().await, Service::start().await);
    let mut owner = s.owner().await;
    for kind in ["oidc", "github"] {
        let id = add(&mut owner, &service, kind).await;
        let mut b = s.browser();
        assert_eq!(sign_in(&mut b, &service, &id, json!({}), "ada").await, "/sign-in?error=not-connected", "no invite, no entry");
        assert_eq!(b.status(Method::GET, "/api/me", Value::Null).await, 401);

        let made = owner.json(Method::POST, "/api/team/invites", json!({ "email": format!("{kind}@x.example"), "role": "editor" })).await;
        let invite = json!({ "invite": token(made["link"].as_str().unwrap()) });
        assert_eq!(sign_in(&mut b, &service, &id, invite.clone(), "ada").await, "/");
        let me = b.get("/api/me").await;
        assert_eq!((&me["member"]["name"], &me["member"]["role"], &me["has_password"], &me["providers"]), (&json!("ada"), &json!("editor"), &json!(false), &json!([id])));
        assert_eq!(s.browser().status(Method::POST, &format!("/api/sign-in/{id}/start"), invite).await, 400, "the invite is used");

        let mut later = s.browser();
        assert_eq!(sign_in(&mut later, &service, &id, json!({}), "ada").await, "/");
        assert_eq!(later.id().await, me["member"]["id"].as_i64().unwrap());
        assert_eq!(later.status(Method::DELETE, &format!("/api/me/providers/{id}"), Value::Null).await, 409, "the only way in stays");
    }
    s.stop().await;
}

#[tokio::test]
async fn connect_while_signed_in() {
    let (s, service) = (Server::start().await, Service::start().await);
    let mut owner = s.owner().await;
    let id = add(&mut owner, &service, "oidc").await;
    let connect = format!("/api/me/providers/{id}");
    let go = owner.json(Method::POST, &connect, Value::Null).await;
    assert_eq!(back(&mut owner, &service.agree(&go, "ada")).await, "/");
    let mut b = s.browser();
    assert_eq!(sign_in(&mut b, &service, &id, json!({}), "ada").await, "/");
    assert_eq!(b.id().await, owner.id().await);

    let mut viewer = s.member(&mut owner, json!({ "role": "viewer" })).await;
    let go = viewer.json(Method::POST, &connect, Value::Null).await;
    assert_eq!(back(&mut viewer, &service.agree(&go, "ada")).await, "/sign-in?error=already-connected", "one account, one person");
    assert_eq!(owner.status(Method::DELETE, &connect, Value::Null).await, 204);
    assert_eq!(sign_in(&mut s.browser(), &service, &id, json!({}), "ada").await, "/sign-in?error=not-connected");
    s.stop().await;
}

/// A link is only as good as a password. Together with any account at a service it must not replace the code.
#[tokio::test]
async fn a_link_and_a_service_do_not_go_around_the_second_factor() {
    let (s, service) = (Server::start().await, Service::start().await);
    let mut owner = s.owner().await;
    let id = add(&mut owner, &service, "oidc").await;
    let mut member = s.member(&mut owner, json!({ "role": "viewer" })).await;
    let member_id = member.id().await;
    crate::factor::turn_on(&s, &mut member).await;

    let link = owner.json(Method::POST, &format!("/api/team/{member_id}/new-link"), Value::Null).await;
    let link = link["link"].as_str().unwrap();
    let mut b = s.browser();
    assert_eq!(sign_in(&mut b, &service, &id, json!({ "invite": token(link) }), "eve").await, "/sign-in?error=second-factor");
    assert_eq!(b.status(Method::GET, "/api/me", Value::Null).await, 401);
    assert_eq!(sign_in(&mut s.browser(), &service, &id, json!({}), "eve").await, "/sign-in?error=not-connected", "the account was not connected");
    assert_eq!(member.status(Method::GET, "/api/me", Value::Null).await, 200, "nothing has changed");
    assert_eq!(b.json(Method::POST, "/api/invites/accept", json!({ "token": token(link), "password": PASSWORD })).await["second_factor"], true, "the link still works with a password, and then asks for the code");

    // A service that was connected while signed in asks for its own second factor.
    let go = owner.json(Method::POST, &format!("/api/me/providers/{id}"), Value::Null).await;
    assert_eq!(back(&mut owner, &service.agree(&go, "ada")).await, "/");
    crate::factor::turn_on(&s, &mut owner).await;
    let mut b = s.browser();
    assert_eq!(sign_in(&mut b, &service, &id, json!({}), "ada").await, "/");
    assert_eq!(b.id().await, owner.id().await);
    s.stop().await;
}

#[tokio::test]
async fn a_way_back_works_once_and_only_in_the_same_browser() {
    let (s, service) = (Server::start().await, Service::start().await);
    let mut owner = s.owner().await;
    let id = add(&mut owner, &service, "oidc").await;
    let go = owner.json(Method::POST, &format!("/api/me/providers/{id}"), Value::Null).await;
    let path = service.agree(&go, "ada");
    let mut other = s.browser();
    assert_eq!(back(&mut other, &path).await, "/sign-in?error=try-again", "another browser");
    let again = owner.clone();
    assert_eq!(back(&mut owner, &path).await, "/");
    assert_eq!(back(&mut again.clone(), &path).await, "/sign-in?error=try-again", "a second time");

    // Another code in place of the real one: the verifier does not fit.
    let mut b = s.browser();
    let (first, second) = (b.json(Method::POST, &format!("/api/sign-in/{id}/start"), json!({})).await, s.browser().json(Method::POST, &format!("/api/sign-in/{id}/start"), json!({})).await);
    let (first, second) = (service.agree(&first, "eve"), service.agree(&second, "ada"));
    let mixed = format!("{}&{}", second.split_once('&').unwrap().0, first.split_once('&').unwrap().1);
    assert_eq!(back(&mut b, &mixed).await, "/sign-in?error=failed");
    assert_eq!(back(&mut b, &format!("/api/sign-in/{id}/callback?error=access_denied")).await, "/sign-in?error=try-again");
    s.stop().await;
}

#[tokio::test]
async fn the_secret_is_encrypted_and_never_shown() {
    let (s, service) = (Server::start().await, Service::start().await);
    let mut owner = s.owner().await;
    let id = add(&mut owner, &service, "oidc").await;
    let stored: Vec<u8> = sqlx::query_scalar("SELECT client_secret FROM sign_in_provider").fetch_one(&s.pg).await.unwrap();
    assert!(!stored.windows(6).any(|w| w == b"s3cret"));
    for path in ["/api/sign-in", "/api/audit", "/api/me", "/api/team"] { assert!(!owner.get(path).await.to_string().contains("s3cret"), "{path}"); }

    // Somebody with access to the database points the service to their own address. The secret does not open.
    let theirs = Service::start().await;
    sqlx::query("UPDATE sign_in_provider SET issuer = $1").bind(&theirs.url).execute(&s.pg).await.unwrap();
    assert_eq!(sign_in(&mut s.browser(), &theirs, &id, json!({}), "ada").await, "/sign-in?error=failed");

    let mut try_add = async |form: Value| owner.status(Method::POST, "/api/providers", form).await;
    for (kind, key, value) in [("oidc", "issuer", "http://id.example"), ("oidc", "issuer", "http://127.0.0.1:1"), ("oidc", "name", "no address"), ("microsoft", "tenant", "a/../b"), ("github", "issuer", "http://git.example")] {
        assert_eq!(try_add(json!({ "kind": kind, key: value, "client_id": "us", "client_secret": "x" })).await, 400, "{kind} {value}");
    }
    s.stop().await;
}
