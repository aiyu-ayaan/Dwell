//! Consent, export and deletion, from the request of an app to the last row on disk.
use crate::setup::*;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use dwell_contract::{Choice, Consent, Identify, Platform, Purpose};
use dwell_server::{clickhouse::ClickHouse, consent, deletion, identity, intake, queue, secret::Key, writer};
use hmac::{Hmac, KeyInit, Mac};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use sqlx::PgPool;
use std::time::Duration;
use uuid::Uuid;

/// ClickHouse is shared between tests, so the app gets a random ID.
async fn app(s: &Server, owner: &mut Browser) -> (i32, String) {
    let id = 1_000_000 + (Uuid::new_v4().as_u128() % 1_000_000_000) as i32;
    sqlx::query(sqlx::AssertSqlSafe(format!("ALTER TABLE app ALTER id RESTART WITH {id}"))).execute(&s.pg).await.unwrap();
    let made = owner.json(Method::POST, "/api/apps", json!({ "name": "A", "platforms": ["web", "android"] })).await;
    (id, made["key"].as_str().unwrap().into())
}

/// One copy of the intake with its own connections, like after a start.
struct Intake { pg: PgPool, address: String, key: String }
impl Intake {
    async fn start(s: &Server, key: &str) -> Self {
        let pg = PgPool::connect_with((*s.pg.connect_options()).clone()).await.unwrap();
        let routes = intake::router(pg.clone(), Some(Key::new(KEY).unwrap())).unwrap();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, routes.into_make_service_with_connect_info::<std::net::SocketAddr>()).await });
        let me = Self { pg, address, key: key.into() };
        while me.send("batch", json!({ "batch": Uuid::nil(), "sent_at": 1, "install": Uuid::nil(), "platform": "web", "events": [] })).await.0 == 503 { tokio::time::sleep(Duration::from_millis(50)).await }
        me
    }
    async fn send(&self, path: &str, body: Value) -> (u16, Value) {
        let answer = reqwest::Client::new().post(format!("{}/v1/{path}", self.address)).header("x-app-key", &self.key).json(&body).send().await.unwrap();
        if answer.status() == 503 { assert!(answer.headers().contains_key("retry-after")) }
        (answer.status().as_u16(), answer.json().await.unwrap_or(Value::Null))
    }
    async fn event(&self, install: Uuid, visitor: Uuid) -> Value {
        let now = chrono::Utc::now().timestamp_millis();
        let (status, receipt) = self.send("batch", json!({ "batch": Uuid::new_v4(), "sent_at": now, "install": install, "platform": "web", "events": [{ "event_id": Uuid::new_v4(), "ts": now - 1000, "visitor": visitor, "session": Uuid::new_v4(), "name": "open", "version": "1", "props": { "note": "x" } }] })).await;
        assert_eq!(status, 200);
        receipt
    }
}

fn token(key: &str, claims: Value) -> String {
    let signed = format!("{}.{}", URL_SAFE_NO_PAD.encode(r#"{"alg":"HS256"}"#), URL_SAFE_NO_PAD.encode(claims.to_string()));
    let mut mac = Hmac::<sha2::Sha256>::new_from_slice(key.as_bytes()).unwrap();
    mac.update(signed.as_bytes());
    format!("{signed}.{}", URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes()))
}

fn row(app: i32, install: Uuid, visitor: Uuid) -> String {
    let now = chrono::Utc::now();
    let at = now.format("%F %T%.3f").to_string();
    json!({ "app": app, "name": "open", "ts": at, "corrected": at, "day": now.date_naive(), "event_id": Uuid::new_v4(), "install": install, "visitor": visitor, "session": visitor, "platform": "web", "version": "1", "country": "", "region": "", "city": "", "props": "{}" }).to_string()
}

/// Rows of these visitors in every table, also those that are only hidden.
async fn on_disk(ch: &ClickHouse, app: i32, visitors: &[Uuid]) -> [u64; 4] {
    let mut n = [0; 4];
    let ids = visitors.iter().map(|v| format!("'{v}'")).collect::<Vec<_>>().join(",");
    for (i, table) in ["events", "activity", "visits", "links"].iter().enumerate() { n[i] = ch.query(&format!("SELECT count() FROM {table} WHERE app = {app} AND visitor IN ({ids}) SETTINGS apply_deleted_mask = 0")).await.unwrap().trim().parse().unwrap() }
    n
}
async fn shown(ch: &ClickHouse, app: i32) -> u64 { ch.query(&format!("SELECT uniqExact(visitor) FROM person_events WHERE app = {app}")).await.unwrap().trim().parse().unwrap() }

/// Every line of every table in PostgreSQL that has one of these texts in it.
async fn in_postgres(pg: &PgPool, texts: &[String]) -> Vec<String> {
    let tables: Vec<String> = sqlx::query_scalar("SELECT table_name::text FROM information_schema.tables WHERE table_schema = 'public' AND table_type = 'BASE TABLE'").fetch_all(pg).await.unwrap();
    let mut found = vec![];
    for table in tables { for text in texts { found.extend(sqlx::query_scalar::<_, String>(sqlx::AssertSqlSafe(format!("SELECT '{table}: ' || t::text FROM \"{table}\" t WHERE position($1 IN t::text) > 0"))).bind(text).fetch_all(pg).await.unwrap()); } }
    found
}

/// As if a minute had passed since every deletion.
async fn a_minute_later(pg: &PgPool) { sqlx::query("UPDATE deletion SET requested_at = requested_at - interval '2 minutes'").execute(pg).await.unwrap(); }
async fn until(what: &str, mut good: impl AsyncFnMut() -> bool) {
    for _ in 0..150 { if good().await { return } tokio::time::sleep(Duration::from_millis(100)).await }
    panic!("{what}");
}

#[tokio::test]
async fn a_no_counts_on_every_device_of_a_person_and_a_yes_only_where_it_was_said() {
    let s = Server::start().await;
    let mut owner = s.owner().await;
    let (id, _) = app(&s, &mut owner).await;
    let t0 = chrono::Utc::now() - chrono::TimeDelta::hours(1);
    let at = |second: i64| t0 + chrono::TimeDelta::seconds(second);
    // The clock of the device is `wrong` milliseconds off. The request needs `slow` seconds.
    let say = async |install: Uuid, visitor: Option<Uuid>, agreed: bool, second: i64, wrong: i64, slow: i64| {
        let device = at(second).timestamp_millis() + wrong;
        let said = Consent { install, visitor, platform: Platform::Web, sent_at: device, choices: vec![Choice { purpose: Purpose::Analytics, agreed, at: device }] };
        consent::save(&s.pg, id, &said, at(second + slow)).await.unwrap()
    };
    let link = async |user: &str, install: Uuid, visitor: Uuid| { identity::link(&s.pg, id, user, &Identify { install, visitor, platform: Platform::Web, token: String::new() }).await.unwrap(); };
    let refused = async |install: Uuid, visitor: Uuid| !consent::refused(&s.pg, id, install, Some(visitor)).await.unwrap().is_empty();
    let no = vec![Purpose::Analytics];

    // One device, nobody signed in. The late copy of an older answer changes nothing, also when it took longer than the newer one.
    let alone = Uuid::new_v4();
    assert_eq!(say(alone, None, true, 0, 0, 0).await, []);
    assert_eq!(say(alone, None, false, 5, 0, 0).await, no);
    assert_eq!(say(alone, None, false, 5, 0, 3).await, no, "the same again");
    assert_eq!(say(alone, None, true, 0, 0, 20).await, no);
    // A clock that was a year ahead and is right now: the newer choice still counts.
    let clock = Uuid::new_v4();
    say(clock, None, true, 0, 365 * 86_400_000, 0).await;
    assert_eq!(say(clock, None, false, 10, 0, 0).await, no);

    // Anna has a computer, a phone and later a tablet. sign-ins are dated back, because the choices are.
    let (computer, phone, tablet) = (Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4());
    let (anna_c, anna_p, anna_t, ben_c) = (Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4());
    say(computer, None, true, 0, 0, 0).await;
    say(phone, None, true, 0, 0, 0).await;
    link("anna", computer, anna_c).await; link("anna", phone, anna_p).await;
    sqlx::query("UPDATE visitor SET linked_at = $1").bind(at(1)).execute(&s.pg).await.unwrap();
    assert!(!refused(computer, anna_c).await && !refused(phone, anna_p).await);
    assert_eq!(say(phone, Some(anna_p), false, 10, 0, 0).await, no);
    assert!(refused(computer, anna_c).await, "her no on the phone counts on the computer");
    say(tablet, None, true, 20, 0, 0).await;
    link("anna", tablet, anna_t).await;
    assert!(refused(tablet, anna_t).await, "a yes from before the sign-in does not take back her no");
    assert_eq!(say(computer, Some(anna_c), true, 30, 0, 0).await, [], "asked again there, signed in");
    assert!(refused(phone, anna_p).await && refused(tablet, anna_t).await, "that yes switches on nothing else");
    // Ben uses the same computer and agrees. Anna's no elsewhere stays.
    link("ben", computer, ben_c).await;
    sqlx::query("UPDATE visitor SET linked_at = $1 WHERE id = $2").bind(at(35)).bind(ben_c).execute(&s.pg).await.unwrap();
    say(computer, Some(ben_c), false, 40, 0, 0).await;
    say(computer, Some(ben_c), true, 50, 0, 0).await;
    assert!(refused(phone, anna_p).await && refused(computer, anna_c).await);

    // A device that said no before anybody signed in: the no goes with the person, and not to the next one.
    let (old, new) = (Uuid::new_v4(), Uuid::new_v4());
    let (cleo_1, cleo_2, dora_1, dora_2) = (Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4());
    say(old, None, false, 0, 0, 0).await;
    for (user, install, visitor) in [("cleo", old, cleo_1), ("cleo", new, cleo_2), ("dora", old, dora_1), ("dora", new, dora_2)] { link(user, install, visitor).await; }
    assert!(refused(new, cleo_2).await && !refused(new, dora_2).await);

    // Over HTTP.
    let keys: String = sqlx::query_scalar("SELECT key FROM app_key").fetch_one(&s.pg).await.unwrap();
    let intake = Intake::start(&s, &keys).await;
    let now = chrono::Utc::now().timestamp_millis();
    let body = |install: Uuid, platform: &str, choices: Value| json!({ "install": install, "platform": platform, "sent_at": now, "choices": choices });
    let both = json!([{ "purpose": "analytics", "agreed": true, "at": now }, { "purpose": "promotions", "agreed": false, "at": now }]);
    let fresh = Uuid::new_v4();
    for _ in 0..2 { assert_eq!(intake.send("consent", body(fresh, "web", both.clone())).await, (200, json!({ "install": fresh, "refused_purposes": ["promotions"] }))); }
    for bad in [body(Uuid::nil(), "web", both.clone()), body(Uuid::new_v4(), "desktop", both.clone()), body(fresh, "web", json!([])), body(fresh, "web", json!([{ "purpose": "ads", "agreed": true, "at": now }])), body(fresh, "web", json!([{ "purpose": "analytics", "agreed": true, "at": -1 }]))] { assert_eq!(intake.send("consent", bad.clone()).await.0, 422, "{bad}"); }
    // Events of Anna's phone are refused, and the answer names her. Ben's on the computer are taken.
    let receipt = intake.event(phone, anna_p).await;
    assert_eq!((&receipt["accepted"], &receipt["refused_visitors"], receipt["refused"].as_array().unwrap().len()), (&json!(0), &json!([anna_p]), 1));
    let receipt = intake.event(computer, ben_c).await;
    assert_eq!((&receipt["accepted"], receipt.get("refused_visitors"), receipt.get("deleted_visitors")), (&json!(1), None, None));
    // She says yes on the phone. Her next event is taken at once, although this intake has not read the list again.
    assert_eq!(intake.send("consent", json!({ "install": phone, "visitor": anna_p, "platform": "web", "sent_at": now, "choices": [{ "purpose": "analytics", "agreed": true, "at": now }] })).await.1["refused_purposes"], json!([]));
    assert_eq!(intake.event(phone, anna_p).await["accepted"], 1);

    let state = owner.get(&format!("/api/apps/{id}/privacy")).await;
    assert_eq!((&state["anonymous"], &state["server_key"], &state["consent"][1]), (&json!(false), &json!(false), &json!({ "purpose": "promotions", "agreed": 0, "refused": 1 })));
    // PostgreSQL is gone: a choice waits on the device, and events still arrive.
    intake.pg.close().await;
    assert_eq!(intake.send("consent", body(fresh, "web", both)).await.0, 503);
    assert_eq!(intake.event(computer, ben_c).await["accepted"], 1);
    assert_eq!(intake.event(tablet, anna_t).await["accepted"], 0, "the last known no counts");
    s.stop().await;
}

#[tokio::test]
async fn after_a_deletion_nothing_is_left_and_nothing_comes_back() {
    let s = Server::start().await;
    let mut owner = s.owner().await;
    let (id, app_key) = app(&s, &mut owner).await;
    let ch = ClickHouse::from_env();
    let secret = owner.json(Method::POST, &format!("/api/apps/{id}/sign-in-key"), Value::Null).await["key"].as_str().unwrap().to_owned();
    let first = Intake::start(&s, &app_key).await;
    let writing = tokio::spawn(writer::run(s.pg.clone(), ch.clone()));
    let (computer, phone) = (Uuid::new_v4(), Uuid::new_v4());
    let (anna_c, anna_p, ben, stranger, stranger_install) = (Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4());
    let user = "anna/ü%?&#+ 7"; // the company chooses its IDs
    let now = || chrono::Utc::now().timestamp();
    let old_token = token(&secret, json!({ "sub": user, "iat": now() - 1000, "exp": now() + 3600 }));
    let who = |install: Uuid, visitor: Uuid, token: &str| json!({ "install": install, "visitor": visitor, "platform": "web", "token": token });
    for (install, visitor) in [(computer, anna_c), (phone, anna_p)] { assert_eq!(first.send("identify", who(install, visitor, &old_token)).await, (200, json!({ "visitor": visitor, "refused_purposes": [] }))); }
    assert_eq!(first.send("identify", who(computer, ben, &token(&secret, json!({ "sub": "ben" })))).await.0, 200);
    for (install, visitor) in [(computer, anna_c), (phone, anna_p), (computer, ben), (stranger_install, stranger)] { assert_eq!(first.event(install, visitor).await["accepted"], 1); }
    assert_eq!(first.send("feedback", json!({ "id": Uuid::new_v4(), "install": phone, "platform": "web", "version": "1", "kind": "idea", "message": "From Anna" })).await.0, 200);
    let ms = chrono::Utc::now().timestamp_millis();
    assert_eq!(first.send("consent", json!({ "install": phone, "visitor": anna_p, "platform": "web", "sent_at": ms, "choices": [{ "purpose": "promotions", "agreed": false, "at": ms }] })).await.0, 200);
    until("everything is stored", async || on_disk(&ch, id, &[anna_c, anna_p, ben, stranger]).await == [4, 4, 4, 3]).await;

    // The company's backend asks. Only the secret key opens it.
    let key = owner.json(Method::POST, &format!("/api/apps/{id}/server-key"), Value::Null).await["key"].as_str().unwrap().to_owned();
    let http = reqwest::Client::new();
    let backend = async |method: Method, key: &str, user: &str| http.request(method, format!("{}/v1/people", s.address)).query(&[("user", user)]).bearer_auth(key).header("origin", "https://evil.example").send().await.unwrap();
    for wrong in [&app_key, "", "secret_x"] { for method in [Method::GET, Method::DELETE] { assert_eq!(backend(method, wrong, user).await.status(), 401, "{wrong}"); } }
    assert_eq!((backend(Method::GET, &key, "nobody").await.status(), backend(Method::GET, &key, " ").await.status()), (StatusCode::NOT_FOUND, StatusCode::BAD_REQUEST));
    let answer = backend(Method::GET, &key, user).await;
    assert!(answer.headers().keys().all(|h| !h.as_str().starts_with("access-control")), "no website may read this");
    assert_eq!(answer.headers()["cache-control"], "no-store");
    let all: Value = answer.json().await.unwrap();
    assert_eq!((&all["user"], all["events"].as_array().unwrap().len(), all["devices"].as_array().unwrap().len(), &all["feedback"][0]["message"], &all["consent"][0]["agreed"], &all["refused_everywhere"][0]["purpose"]), (&json!(user), 2, 2, &json!("From Anna"), &json!(false), &json!("promotions")));

    // Deleted, twice, and the second time nothing is wrong.
    for _ in 0..2 { assert_eq!(backend(Method::DELETE, &key, user).await.status(), 204); }
    assert_eq!((backend(Method::GET, &key, user).await.status(), shown(&ch, id).await), (StatusCode::NOT_FOUND, 2));
    let anna = [user, "anna", "From Anna", &anna_c.to_string(), &anna_p.to_string(), &phone.to_string()].map(str::to_owned);
    assert_eq!(in_postgres(&s.pg, &anna).await, Vec::<String>::new());
    // The team deletes somebody who never signed in.
    assert_eq!(owner.status(Method::DELETE, &format!("/api/apps/{id}/people/{stranger}"), json!({ "confirm": stranger.to_string()[..8] })).await, 204);
    assert_eq!(shown(&ch, id).await, 1);

    // What was on its way: rows and links that a writer had already taken.
    ch.insert_events([row(id, computer, anna_c), row(id, phone, anna_p), row(id, stranger_install, stranger)].join("\n")).await.unwrap();
    ch.insert_links(json!({ "app": id, "visitor": anna_c, "person": Uuid::new_v4() }).to_string()).await.unwrap();
    assert_eq!(shown(&ch, id).await, 4);
    let mut valkey = queue::manager().unwrap();
    let settled = async || sqlx::query_scalar::<_, i64>("SELECT count(*) FROM deletion WHERE settled_at IS NOT NULL").fetch_one(&s.pg).await.unwrap();
    deletion::follow(&s.pg, &ch, &mut valkey).await.unwrap();
    assert_eq!(settled().await, 0, "within a minute something may still arrive");
    a_minute_later(&s.pg).await;
    until("hidden again", async || { deletion::follow(&s.pg, &ch, &mut valkey).await.unwrap(); settled().await == 3 }).await;
    assert_eq!(shown(&ch, id).await, 1);

    // A device that was offline. This intake started after the deletion, and works without PostgreSQL.
    let second = Intake::start(&s, &app_key).await;
    let receipt = second.event(phone, anna_p).await;
    assert_eq!((&receipt["accepted"], &receipt["deleted_visitors"], receipt["refused"].as_array().unwrap().len()), (&json!(0), &json!([anna_p]), 1));
    assert_eq!(second.event(stranger_install, stranger).await["accepted"], 0);
    let new_token = token(&secret, json!({ "sub": user, "iat": now() + 1, "exp": now() + 3600 }));
    let (offline, fresh) = (Uuid::new_v4(), Uuid::new_v4());
    assert_eq!(second.send("identify", who(phone, offline, &old_token)).await, (403, json!({ "error": "deleted" })), "a sign-in from before");
    assert_eq!(second.send("identify", who(phone, offline, &token(&secret, json!({ "sub": user })))).await.0, 403, "a token without a time");
    assert_eq!(second.send("identify", who(phone, anna_p, &new_token)).await.0, 409, "a deleted visitor");
    // She signs up again and is somebody new.
    assert_eq!(second.send("identify", who(phone, fresh, &new_token)).await.0, 200);
    assert_eq!(second.event(phone, fresh).await["accepted"], 1);
    until("the new Anna is stored", async || on_disk(&ch, id, &[fresh]).await == [1; 4]).await;
    second.pg.close().await;
    assert_eq!(second.event(phone, anna_p).await["accepted"], 0, "also while PostgreSQL is down");

    // The night: gone from disk in every table, and closed.
    assert!(on_disk(&ch, id, &[anna_c, anna_p, stranger]).await.iter().sum::<u64>() > 0, "hidden is not removed");
    let open = async || sqlx::query_scalar::<_, i64>("SELECT count(*) FROM deletion WHERE finished_at IS NULL").fetch_one(&s.pg).await.unwrap();
    deletion::night(&s.pg, &ch).await.unwrap();
    assert_eq!((on_disk(&ch, id, &[anna_c, anna_p, stranger]).await, on_disk(&ch, id, &[ben, fresh]).await, open().await), ([0; 4], [2; 4], 0));
    // An intake that did not hear of it lets something in much later. The next night finds it.
    ch.insert_events(row(id, phone, anna_p)).await.unwrap();
    deletion::night(&s.pg, &ch).await.unwrap();
    assert_eq!((on_disk(&ch, id, &[anna_p]).await, open().await), ([0; 4], 0));

    // A backup from before the deletion comes back. The records were saved beside it.
    let lines = deletion::lines(&s.pg).await.unwrap();
    assert!(lines.len() == 3 && !lines.join("").contains("anna") && !lines.join("").contains(&anna_c.to_string()));
    sqlx::query("DELETE FROM deletion").execute(&s.pg).await.unwrap();
    sqlx::query("DELETE FROM person WHERE user_id = $1").bind(user).execute(&s.pg).await.unwrap();
    for (install, visitor) in [(computer, anna_c), (phone, anna_p)] { identity::link(&s.pg, id, user, &Identify { install, visitor, platform: Platform::Web, token: String::new() }).await.unwrap(); }
    ch.insert_events([row(id, computer, anna_c), row(id, phone, anna_p), row(id, stranger_install, stranger)].join("\n")).await.unwrap();
    for install in [phone, stranger_install] { sqlx::query("INSERT INTO feedback (app_id, id, install, kind, message, platform, version, country) VALUES ($1, $2, $3, 'idea', 'From Anna', 'web', '1', '')").bind(id).bind(Uuid::new_v4()).bind(install).execute(&s.pg).await.unwrap(); }
    for _ in 0..2 { for line in &lines { deletion::apply(&s.pg, &ch, line).await.unwrap(); } }
    assert_eq!(deletion::lines(&s.pg).await.unwrap(), lines, "each record once, as it was");
    assert_eq!(in_postgres(&s.pg, &anna[1..5]).await, Vec::<String>::new());
    assert_eq!(on_disk(&ch, id, &[ben]).await, [1; 4]);
    assert_eq!(ch.query(&format!("SELECT count() FROM events WHERE app = {id} AND visitor IN ('{anna_c}', '{anna_p}', '{stranger}')")).await.unwrap().trim(), "0");
    assert!(deletion::apply(&s.pg, &ch, "no").await.is_err());

    // Records go after 90 days, and only finished ones.
    a_minute_later(&s.pg).await;
    until("settled", async || { deletion::follow(&s.pg, &ch, &mut valkey).await.unwrap(); settled().await == 3 }).await;
    sqlx::query("UPDATE deletion SET requested_at = now() - interval '91 days'").execute(&s.pg).await.unwrap();
    deletion::night(&s.pg, &ch).await.unwrap();
    assert_eq!(deletion::lines(&s.pg).await.unwrap(), Vec::<String>::new());

    assert_eq!(owner.status(Method::DELETE, &format!("/api/apps/{id}/server-key"), Value::Null).await, 204);
    assert_eq!(backend(Method::GET, &key, "ben").await.status(), 401);
    let changes = owner.get("/api/audit").await;
    let by_backend = changes.as_array().unwrap().iter().filter(|c| c["details"]["by"] == "server" && c["app"] == id).map(|c| c["action"].as_str().unwrap()).collect::<Vec<_>>();
    assert_eq!(by_backend, ["person.remove", "person.remove", "person.export"]);
    writing.abort();
    assert_eq!(owner.status(Method::DELETE, &format!("/api/apps/{id}"), json!({ "confirm": "A" })).await, 204);
    s.stop().await;
}

#[tokio::test]
async fn a_restart_between_the_deletion_and_the_rest_loses_nothing() {
    let s = Server::start().await;
    let mut owner = s.owner().await;
    let (id, _) = app(&s, &mut owner).await;
    let (ch, install, visitor) = (ClickHouse::from_env(), Uuid::new_v4(), Uuid::new_v4());
    // Somebody who signed in and did nothing yet can be deleted too.
    let quiet = Uuid::new_v4();
    let person = identity::link(&s.pg, id, "quiet", &Identify { install: quiet, visitor: quiet, platform: Platform::Web, token: String::new() }).await.unwrap().person;
    assert_eq!(owner.status(Method::DELETE, &format!("/api/apps/{id}/people/{person}"), json!({ "confirm": person.to_string()[..8] })).await, 204);
    assert_eq!(in_postgres(&s.pg, &["quiet".into(), quiet.to_string()]).await, Vec::<String>::new());

    ch.insert_events(row(id, install, visitor)).await.unwrap();
    // The admin service ends right after PostgreSQL has saved.
    let mut tx = s.pg.begin().await.unwrap();
    let all = deletion::erase(&mut tx, id, None, vec![visitor], vec![install]).await.unwrap();
    deletion::record(&mut tx, id, None, &all).await.unwrap();
    tx.commit().await.unwrap();
    assert_eq!(shown(&ch, id).await, 1);
    deletion::follow(&s.pg, &ch, &mut queue::manager().unwrap()).await.unwrap();
    assert_eq!(shown(&ch, id).await, 0, "the next service that starts goes on");

    assert_eq!(owner.get("/api/overdue-deletions").await, json!([]));
    sqlx::query("UPDATE deletion SET due_at = now() - interval '1 minute'").execute(&s.pg).await.unwrap();
    let late = owner.get("/api/overdue-deletions").await;
    assert_eq!((&late[0]["app"], &late[0]["name"], &late[0]["count"]), (&json!(id), &json!("A"), &json!(2)));

    // A whole app, and a backup that knows it.
    ch.insert_events(row(id, install, Uuid::new_v4())).await.unwrap();
    assert_eq!(owner.status(Method::DELETE, &format!("/api/apps/{id}"), json!({ "confirm": "A" })).await, 204);
    assert_eq!(shown(&ch, id).await, 0);
    let lines = deletion::lines(&s.pg).await.unwrap();
    sqlx::query("DELETE FROM deletion").execute(&s.pg).await.unwrap();
    sqlx::query("INSERT INTO app (id, name) OVERRIDING SYSTEM VALUE VALUES ($1, 'A')").bind(id).execute(&s.pg).await.unwrap();
    sqlx::query("ALTER TABLE app ALTER id RESTART WITH 5").execute(&s.pg).await.unwrap();
    for line in &lines { deletion::apply(&s.pg, &ch, line).await.unwrap(); }
    assert_eq!(owner.get("/api/apps").await, json!([]));
    assert!(owner.json(Method::POST, "/api/apps", json!({ "name": "B", "platforms": ["web"] })).await["id"].as_i64().unwrap() > id.into(), "a new app does not get the number of a deleted one");
    s.stop().await;
}

#[tokio::test]
async fn an_anonymous_app_links_nobody() {
    let s = Server::start().await;
    let mut owner = s.owner().await;
    let (id, app_key) = app(&s, &mut owner).await;
    let secret = owner.json(Method::POST, &format!("/api/apps/{id}/sign-in-key"), Value::Null).await["key"].as_str().unwrap().to_owned();
    assert_eq!(owner.status(Method::PUT, &format!("/api/apps/{id}/privacy"), json!({ "anonymous": true })).await, 204);
    assert_eq!(owner.get(&format!("/api/apps/{id}/privacy")).await["anonymous"], true);
    let intake = Intake::start(&s, &app_key).await;
    let one = Uuid::new_v4();
    assert_eq!(intake.send("identify", json!({ "install": one, "visitor": one, "platform": "web", "token": token(&secret, json!({ "sub": "anna" })) })).await.0, 403);
    assert_eq!(in_postgres(&s.pg, &["anna".into(), one.to_string()]).await, Vec::<String>::new());
    s.stop().await;
}
