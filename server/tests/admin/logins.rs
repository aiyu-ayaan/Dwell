//! ID tokens of an app's own login service. A small copy of such a service makes real keys and tokens.
use crate::setup::*;
use aws_lc_rs::{rand::SystemRandom, rsa::KeySize, signature::{self, EcdsaKeyPair, KeyPair, RsaKeyPair}};
use axum::{Json, Router, http::StatusCode, routing::get};
use dwell_server::{admin::Reader, login::{Refused, Service, usable}, secret::base64_url as b64, settings};
use reqwest::Method;
use serde_json::{Value, json};
use std::{io::{BufRead, BufReader}, process::{Child, Command, Stdio}, sync::{Arc, Mutex}, time::Duration};

fn now() -> i64 { chrono::Utc::now().timestamp() }

enum Key { Rsa(RsaKeyPair), Ec(EcdsaKeyPair) }

impl Key {
    fn rsa() -> Self { Self::Rsa(RsaKeyPair::generate(KeySize::Rsa2048).unwrap()) }
    fn ec() -> Self { Self::Ec(EcdsaKeyPair::generate(&signature::ECDSA_P256_SHA256_FIXED_SIGNING).unwrap()) }
    fn alg(&self) -> &'static str { match self { Self::Rsa(_) => "RS256", Self::Ec(_) => "ES256" } }

    fn public(&self, kid: &str) -> Value {
        match self {
            // The key is a sequence of two numbers. With 2048 bits, n is always at this place.
            Self::Rsa(k) => json!({ "kty": "RSA", "use": "sig", "alg": "RS256", "kid": kid, "n": b64(&k.public_key().as_ref()[9..265]), "e": "AQAB" }),
            Self::Ec(k) => { let point = k.public_key().as_ref(); json!({ "kty": "EC", "crv": "P-256", "kid": kid, "x": b64(&point[1..33]), "y": b64(&point[33..]) }) }
        }
    }

    fn token(&self, head: Value, claims: &Value) -> String {
        let signed = format!("{}.{}", b64(head.to_string().as_bytes()), b64(claims.to_string().as_bytes()));
        let rng = SystemRandom::new();
        let signature = match self {
            Self::Rsa(k) => { let mut s = vec![0; k.public_modulus_len()]; k.sign(&signature::RSA_PKCS1_SHA256, &rng, signed.as_bytes(), &mut s).unwrap(); s }
            Self::Ec(k) => k.sign(&rng, signed.as_bytes()).unwrap().as_ref().to_vec(),
        };
        format!("{signed}.{}", b64(&signature))
    }
    fn sign(&self, kid: &str, claims: &Value) -> String { self.token(json!({ "alg": self.alg(), "kid": kid }), claims) }
}

fn with(mut claims: Value, change: Value) -> Value {
    for (k, v) in change.as_object().unwrap() { if v.is_null() { claims.as_object_mut().unwrap().remove(k); } else { claims[k] = v.clone() } }
    claims
}

/// What the backend of a company signs with its key.
fn own(claims: &Value, key: &[u8], alg: &str) -> String {
    let signed = format!("{}.{}", b64(json!({ "alg": alg, "kid": "one" }).to_string().as_bytes()), b64(claims.to_string().as_bytes()));
    let mac = aws_lc_rs::hmac::sign(&aws_lc_rs::hmac::Key::new(aws_lc_rs::hmac::HMAC_SHA256, key), signed.as_bytes());
    format!("{signed}.{}", b64(mac.as_ref()))
}

#[test]
fn only_a_token_of_the_login_service_for_this_app_names_a_person() {
    let (rsa, ec, stranger) = (Key::rsa(), Key::ec(), Key::rsa());
    let good = json!({ "iss": "https://id.example", "aud": "us", "sub": "ada", "iat": 900, "exp": 4600 });
    // The keys were read at 1000. It is 1000 now.
    let service = Service { issuer: "https://id.example".into(), audiences: vec!["us".into(), "us-android".into()], keys: usable(&json!({ "keys": [rsa.public("one"), ec.public("two")] })), keys_at: 1000 };
    let read = |token: String| service.user(&token, 1000);
    for (key, kid) in [(&rsa, "one"), (&ec, "two")] {
        assert_eq!(read(key.sign(kid, &good)).as_deref(), Ok("ada"));
        assert_eq!(read(key.token(json!({ "alg": key.alg() }), &good)).as_deref(), Ok("ada"), "no name of a key, but it fits");
        for change in [json!({ "aud": ["us"], "azp": "a-part-of-the-app" }), json!({ "aud": ["other", "us"], "azp": "us" }), json!({ "aud": "us-android" }), json!({ "nbf": 1050 }), json!({ "exp": 1000.5 })] {
            assert_eq!(read(key.sign(kid, &with(good.clone(), change.clone()))).as_deref(), Ok("ada"), "{change}");
        }
        for (change, why) in [
            (json!({ "iss": "https://evil.example" }), Refused::Issuer), (json!({ "iss": "https://id.example/" }), Refused::Issuer), (json!({ "iss": null }), Refused::Issuer),
            (json!({ "aud": "other" }), Refused::Audience), (json!({ "aud": ["other"] }), Refused::Audience), (json!({ "aud": null }), Refused::Audience), (json!({ "aud": ["us", "other"], "azp": "other" }), Refused::Audience),
            (json!({ "exp": 1000 }), Refused::Expired), (json!({ "exp": null }), Refused::Form), (json!({ "exp": "4600" }), Refused::Form), (json!({ "nbf": 1061 }), Refused::Early),
            (json!({ "sub": null }), Refused::Nobody), (json!({ "sub": " " }), Refused::Nobody), (json!({ "sub": "x".repeat(201) }), Refused::Nobody), (json!({ "sub": "a\0" }), Refused::Nobody),
            (json!({ "iss": "https://evil.example", "exp": 1 }), Refused::Issuer),
        ] { assert_eq!(read(key.sign(kid, &with(good.clone(), change.clone()))), Err(why), "{change}"); }
    }

    // A forged one, also with a hint where "its" key is.
    let theirs = stranger.public("one");
    for head in [json!({ "alg": "RS256", "kid": "one" }), json!({ "alg": "RS256" }), json!({ "alg": "RS256", "kid": "one", "jwk": theirs, "jku": "https://evil.example/keys", "x5u": "https://evil.example/cert" })] {
        assert_eq!(read(stranger.token(head.clone(), &good)), Err(Refused::Signature), "{head}");
    }
    let expired = with(good.clone(), json!({ "exp": 1 }));
    assert_eq!(read(stranger.sign("one", &expired)), Err(Refused::Signature), "a forged one is not only too old");
    let (signed, signature) = rsa.sign("one", &good).rsplit_once('.').map(|(a, b)| (a.to_owned(), b.to_owned())).unwrap();
    let other = b64(with(good.clone(), json!({ "sub": "eve" })).to_string().as_bytes());
    assert_eq!(read(format!("{}.{other}.{signature}", signed.split('.').next().unwrap())), Err(Refused::Signature), "changed after signing");

    // No signature, the public key as a secret one, and a key for something else.
    let n = rsa.public("one")["n"].as_str().unwrap().to_owned();
    for alg in ["none", "HS256", "RS512", "PS256", ""] { assert_eq!(read(own(&good, n.as_bytes(), alg)), Err(Refused::Algorithm), "{alg}"); }
    assert_eq!(read(own(&good, n.as_bytes(), "RS256")), Err(Refused::Signature));
    assert_eq!(read(rsa.token(json!({ "alg": "ES256", "kid": "one" }), &good)), Err(Refused::Signature), "the key decides how it is used");
    assert_eq!(read(rsa.token(json!({ "alg": "RS256", "kid": "one", "crit": ["b64"], "b64": false }), &good)), Err(Refused::Algorithm));
    for text in ["", "..", "a.b.c", "a.b", &format!("{signed}."), &format!("{signed}.{signature}.x")] { assert!(read(text.to_string()).is_err(), "{text}"); }

    // A key that is not here: a new one only when the token is younger than the keys.
    let late = |iat: Value| read(stranger.sign("three", &with(good.clone(), json!({ "iat": iat }))));
    for iat in [941, 1000, 1060] { assert_eq!(late(json!(iat)), Err(Refused::NewKey), "{iat}"); }
    for iat in [json!(940), json!(1061), Value::Null] { assert_eq!(late(iat.clone()), Err(Refused::Signature), "{iat}"); }
    assert_eq!(read(stranger.sign("three", &with(expired, json!({ "iat": 1000 })))), Err(Refused::Expired), "a fresh one is needed anyway");
    assert_eq!(read(stranger.sign("three", &with(good.clone(), json!({ "aud": "other", "iat": 1000 })))), Err(Refused::Audience), "no reason to ask the service");
}

#[test]
fn keys_that_cannot_check_a_signature_are_left_out() {
    let (rsa, ec) = (Key::rsa(), Key::ec());
    let keys = |k: Value| usable(&json!({ "keys": [k] })).len();
    assert_eq!((keys(rsa.public("a")), keys(ec.public("b")), keys(with(rsa.public("a"), json!({ "use": null, "alg": null, "x5c": ["…"] })))), (1, 1, 1));
    for bad in [with(rsa.public("a"), json!({ "use": "enc" })), with(rsa.public("a"), json!({ "alg": "RSA-OAEP" })), with(rsa.public("a"), json!({ "n": b64(&[255; 128]) })), with(ec.public("b"), json!({ "crv": "P-384" })), with(ec.public("b"), json!({ "x": "AA" })), json!({ "kty": "oct", "k": "c2VjcmV0", "kid": "one", "alg": "HS256" }), json!(1)] {
        assert_eq!(keys(bad.clone()), 0, "{bad}");
    }
    for odd in [json!({}), json!([]), json!({ "keys": "none" })] { assert!(usable(&odd).is_empty()); }
}

/// A login service. `keys` is what it shows now, None: it is down. `asked` counts how often somebody wanted them.
struct Fake { url: String, keys: Arc<Mutex<Option<Value>>>, asked: Arc<Mutex<u32>> }

impl Fake {
    async fn start(keys: Value) -> Self {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let (keys, asked) = (Arc::new(Mutex::new(Some(keys))), Arc::new(Mutex::new(0)));
        // Like Auth0, with a slash at the end.
        let about = json!({ "issuer": format!("{url}/"), "jwks_uri": format!("{url}/keys") });
        let answer = { let (keys, asked) = (keys.clone(), asked.clone()); async move || { *asked.lock().unwrap() += 1; keys.lock().unwrap().clone().map(|k| Json(json!({ "keys": k }))).ok_or(StatusCode::BAD_GATEWAY) } };
        let routes = Router::new().route("/.well-known/openid-configuration", get(async move || Json(about))).route("/keys", get(answer))
            .route("/liar/.well-known/openid-configuration", get(async || Json(json!({ "issuer": "https://id.example", "jwks_uri": "https://id.example/keys" }))));
        tokio::spawn(async move { axum::serve(listener, routes).await });
        Self { url, keys, asked }
    }
    fn show(&self, keys: Option<Value>) { *self.keys.lock().unwrap() = keys }
    fn asked(&self) -> u32 { *self.asked.lock().unwrap() }
    fn claims(&self, sub: &str) -> Value { json!({ "iss": format!("{}/", self.url), "aud": "us", "sub": sub, "iat": now(), "exp": now() + 3600 }) }
}

#[tokio::test]
async fn a_login_service_is_tested_and_saved_in_the_settings() {
    let (key, stranger) = (Key::rsa(), Key::rsa());
    let (s, service) = (Server::start().await, Fake::start(json!([key.public("one")])).await);
    let mut owner = s.owner().await;
    let app = owner.json(Method::POST, "/api/apps", json!({ "name": "A", "platforms": ["web"] })).await["id"].clone();
    let (path, form) = (format!("/api/apps/{app}/login"), json!({ "kind": "auth0", "issuer": service.url, "audiences": [" us ", "", "us"] }));

    let test = format!("{path}/test");
    assert_eq!(owner.json(Method::POST, &test, form.clone()).await, json!({ "keys": 1, "token": null }));
    let token = key.sign("one", &service.claims("ada"));
    assert_eq!(owner.json(Method::POST, &test, with(form.clone(), json!({ "token": token }))).await["token"], json!({ "user": "ada" }));
    for (token, word) in [(stranger.sign("one", &service.claims("ada")), "not signed"), (stranger.sign("two", &service.claims("ada")), "not signed"), (key.sign("one", &with(service.claims("ada"), json!({ "aud": "other" }))), "client ID"), (key.sign("one", &with(service.claims("ada"), json!({ "exp": 5 }))), "expired"), ("hello".into(), "not a token")] {
        let answer = owner.json(Method::POST, &test, with(form.clone(), json!({ "token": token }))).await;
        assert!(answer["token"]["problem"].as_str().unwrap().contains(word), "{answer}");
    }
    assert_eq!(owner.get(&path).await, Value::Null, "a test saves nothing");
    assert_eq!(owner.get("/api/apps").await[0]["signs_in"], false);

    for (change, word) in [(json!({ "audiences": [] }), "client ID"), (json!({ "issuer": "http://id.example" }), "https://"), (json!({ "issuer": "https://id.example/?a" }), "https://"), (json!({ "issuer": "id.example" }), "https://"),
        (json!({ "issuer": format!("{}/liar", service.url) }), "as expected"), (json!({ "issuer": format!("{}/nothing", service.url) }), "as expected"), (json!({ "issuer": "https://10.1.2.3" }), "private network")] {
        let answer = owner.send(Method::PUT, &path, with(form.clone(), change.clone())).await;
        assert_eq!(answer.status(), 400, "{change}");
        assert!(answer.text().await.unwrap().contains(word), "{change}");
    }
    assert_eq!(owner.status(Method::PUT, "/api/apps/999/login", form.clone()).await, 404);
    assert_eq!(owner.status(Method::PUT, &path, form).await, 204);
    let saved = owner.get(&path).await;
    assert_eq!((&saved["kind"], &saved["issuer"], &saved["audiences"], &saved["unreachable"]), (&json!("auth0"), &json!(format!("{}/", service.url)), &json!(["us"]), &json!(false)));
    let listed = owner.get("/api/apps").await;
    assert_eq!((&listed[0]["signs_in"], &listed[0]["login"], &listed[0]["sign_in_key"]), (&json!(true), &json!("auth0"), &json!(false)));
    assert_eq!(owner.status(Method::DELETE, &path, Value::Null).await, 204);
    assert_eq!(owner.get(&path).await, Value::Null);
    let log = owner.get("/api/audit").await.to_string();
    assert!(log.contains("login.change") && log.contains("login.remove") && !log.contains("eyJ"));
    s.stop().await;
}

#[tokio::test]
async fn keys_are_read_again_when_wanted_but_not_more_than_once_a_minute() {
    let (old, new) = (Key::ec(), Key::ec());
    let (s, service) = (Server::start().await, Fake::start(json!([old.public("old")])).await);
    let mut owner = s.owner().await;
    let made = owner.json(Method::POST, "/api/apps", json!({ "name": "A", "platforms": ["web"] })).await;
    let path = format!("/api/apps/{}/login", made["id"]);
    owner.status(Method::PUT, &path, json!({ "kind": "oidc", "issuer": service.url, "audiences": ["us"] })).await;
    let reader = Reader::new(vec!["127.0.0.0/8".parse().unwrap()]).unwrap();
    let sql = async |sql: &'static str| { sqlx::query(sql).execute(&s.pg).await.unwrap(); };
    let user = async |token: String| dwell_server::apps::keys(&s.pg).await.unwrap()[made["key"].as_str().unwrap()].login.as_ref().unwrap().user(&token, now());
    assert_eq!(service.asked(), 1);

    reader.read_due(&s.pg).await.unwrap();
    sql("UPDATE app_login SET wanted_at = now()").await;
    reader.read_due(&s.pg).await.unwrap();
    assert_eq!(service.asked(), 1, "they were read less than a minute ago");

    service.show(Some(json!([old.public("old"), new.public("new")])));
    assert_eq!(user(new.sign("new", &service.claims("ada"))).await, Err(Refused::NewKey));
    sql("UPDATE app_login SET tried_at = now() - interval '61 seconds', keys_at = now() - interval '61 seconds'").await;
    tokio::join!(async { reader.read_due(&s.pg).await.unwrap() }, async { reader.read_due(&s.pg).await.unwrap() });
    assert_eq!(service.asked(), 2, "two services at once ask once");
    assert_eq!(user(new.sign("new", &service.claims("ada"))).await.as_deref(), Ok("ada"));
    sql("UPDATE app_login SET tried_at = now() - interval '61 seconds'").await;
    reader.read_due(&s.pg).await.unwrap();
    assert_eq!(service.asked(), 2, "nobody wants them any more");

    // The service is down, or shows nothing of use: the last keys stay, and it is asked again a minute later.
    for (n, answer) in [(3, None), (4, Some(json!([]))), (5, Some(json!("broken")))] {
        service.show(answer);
        sql("UPDATE app_login SET keys_at = now() - interval '3 hours', tried_at = now() - interval '61 seconds'").await;
        for _ in 0..2 { reader.read_due(&s.pg).await.unwrap(); }
        assert_eq!(service.asked(), n);
        assert_eq!(user(old.sign("old", &service.claims("ada"))).await.as_deref(), Ok("ada"));
    }
    assert_eq!(owner.get(&path).await["unreachable"], true);
    // A key that the service took back stops working.
    service.show(Some(json!([new.public("new")])));
    sql("UPDATE app_login SET tried_at = now() - interval '61 seconds'").await;
    reader.read_due(&s.pg).await.unwrap();
    assert!(user(old.sign("old", &with(service.claims("ada"), json!({ "iat": now() - 100 })))).await == Err(Refused::Signature) && owner.get(&path).await["unreachable"] == false);
    s.stop().await;
}

/// The real service, stopped at the end of the test.
struct Intake { child: Child, address: String }
impl Drop for Intake { fn drop(&mut self) { let _ = self.child.kill(); let _ = self.child.wait(); } }

impl Intake {
    async fn start(database: &str) -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_dwell-server")).arg("intake").env("DATABASE_URL", database).env("LISTEN", "127.0.0.1:0").env("DWELL_SECRET_KEY", "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=").stderr(Stdio::piped()).spawn().unwrap();
        let mut lines = BufReader::new(child.stderr.take().unwrap()).lines().map_while(Result::ok);
        let address = lines.find_map(|l| l.strip_prefix("intake: listening on ").map(|a| format!("http://{a}"))).expect("the intake starts");
        std::thread::spawn(move || lines.for_each(|l| eprintln!("{l}")));
        Self { child, address }
    }
    /// The status and the word in the answer.
    async fn say(&self, app: &str, visitor: uuid::Uuid, token: &str) -> (u16, String) {
        let answer = reqwest::Client::new().post(format!("{}/v1/identify", self.address)).header("x-app-key", app).json(&json!({ "install": visitor, "visitor": visitor, "platform": "web", "token": token })).send().await.unwrap();
        let (status, wait) = (answer.status().as_u16(), answer.headers().get("retry-after").map(|v| v.to_str().unwrap().to_owned()));
        let body: Value = answer.json().await.unwrap_or_default();
        (status, wait.or(body["error"].as_str().map(Into::into)).unwrap_or_default())
    }
}

#[tokio::test]
async fn the_intake_links_refuses_and_waits() {
    let (key, new, stranger) = (Key::rsa(), Key::ec(), Key::rsa());
    let (s, service) = (Server::start().await, Fake::start(json!([key.public("one")])).await);
    let mut owner = s.owner().await;
    let mut apps = vec![];
    for name in ["Both", "Service", "Own key", "Neither"] { apps.push(owner.json(Method::POST, "/api/apps", json!({ "name": name, "platforms": ["web"] })).await); }
    let form = json!({ "kind": "oidc", "issuer": service.url, "audiences": ["us"] });
    for i in [0, 1] { assert_eq!(owner.status(Method::PUT, &format!("/api/apps/{}/login", apps[i]["id"]), form.clone()).await, 204); }
    let mut secrets = vec![];
    for i in [0, 2] { secrets.push(owner.json(Method::POST, &format!("/api/apps/{}/sign-in-key", apps[i]["id"]), Value::Null).await["key"].as_str().unwrap().to_owned()); }
    let [both, only_service, only_key, neither] = [0, 1, 2, 3].map(|i| apps[i]["key"].as_str().unwrap());

    let url = settings::database_url();
    let name: String = sqlx::query_scalar("SELECT current_database()").fetch_one(&s.pg).await.unwrap();
    let intake = Intake::start(&format!("{}/{name}", url.rsplit_once('/').unwrap().0)).await;
    let id = uuid::Uuid::new_v4;
    for _ in 0..50 { if intake.say(both, id(), "x").await.0 != 503 { break } tokio::time::sleep(Duration::from_millis(100)).await }

    let (theirs, ours) = (key.sign("one", &service.claims("ada")), own(&json!({ "sub": "ada" }), secrets[0].as_bytes(), "HS256"));
    let visitor = id();
    for (app, visitor, token) in [(both, visitor, &theirs), (both, visitor, &theirs), (both, id(), &ours), (only_service, id(), &theirs), (only_key, id(), &own(&json!({ "sub": "ada" }), secrets[1].as_bytes(), "HS256"))] { assert_eq!(intake.say(app, visitor, token).await, (200, String::new())); }
    let people: i64 = sqlx::query_scalar("SELECT count(*) FROM person WHERE app_id = $1").bind(apps[0]["id"].as_i64().unwrap() as i32).fetch_one(&s.pg).await.unwrap();
    assert_eq!(people, 1, "the same ID is the same person, whoever signed it");
    assert_eq!(intake.say(both, visitor, &key.sign("one", &service.claims("ben"))).await.0, 409);

    let public = key.public("one")["n"].as_str().unwrap().to_owned();
    let (old, forged) = (key.sign("one", &with(service.claims("ada"), json!({ "exp": now() - 1 }))), stranger.sign("one", &service.claims("ada")));
    for (app, token, word) in [
        (both, &old, "expired"), (both, &own(&json!({ "sub": "ada", "exp": 1 }), secrets[0].as_bytes(), "HS256"), "expired"),
        (both, &forged, "refused"), (both, &own(&json!({ "sub": "ada" }), public.as_bytes(), "HS256"), "refused"), (both, &own(&service.claims("ada"), &[], "none"), "refused"), (both, &"ada".to_owned(), "refused"),
        (only_service, &ours, "off"), (only_key, &theirs, "off"), (neither, &theirs, "off"), (neither, &ours, "off"),
    ] { assert_eq!(intake.say(app, id(), token).await, (403, word.into()), "{token}"); }

    // The service changes its key. The intake says "later", asks through PostgreSQL, and then takes the same token.
    let fresh = new.sign("two", &service.claims("cem"));
    assert_eq!(intake.say(both, id(), &fresh).await, (503, "30".into()));
    let wanted = async || sqlx::query_scalar::<_, i64>("SELECT count(*) FROM app_login WHERE wanted_at IS NOT NULL").fetch_one(&s.pg).await.unwrap();
    for _ in 0..150 { if wanted().await > 0 { break } tokio::time::sleep(Duration::from_millis(100)).await }
    assert_eq!(wanted().await, 1, "only for the app that needs it");
    service.show(Some(json!([key.public("one"), new.public("two")])));
    sqlx::query("UPDATE app_login SET tried_at = now() - interval '61 seconds'").execute(&s.pg).await.unwrap();
    Reader::new(vec!["127.0.0.0/8".parse().unwrap()]).unwrap().read_due(&s.pg).await.unwrap();
    let mut last = (0, String::new());
    for _ in 0..150 { last = intake.say(both, id(), &fresh).await; if last.0 != 503 { break } tokio::time::sleep(Duration::from_millis(100)).await }
    assert_eq!(last.0, 200);
    drop(intake);
    s.stop().await;
}
