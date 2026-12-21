//! Controls, feedback and reports.
use crate::setup::*;
use dwell_server::clickhouse::ClickHouse;
use reqwest::Method;
use serde_json::{Value, json};
use uuid::Uuid;

#[tokio::test]
async fn a_control_keeps_its_history_and_nobody_overwrites_somebody_else() {
    let s = Server::start().await;
    let mut owner = s.owner().await;
    let app = owner.json(Method::POST, "/api/apps", json!({ "name": "A", "platforms": ["web"] })).await["id"].clone();
    let (all, one) = (format!("/api/apps/{app}/controls"), format!("/api/apps/{app}/controls/pdf_export"));
    let new = |key: &str| json!({ "key": key, "kind": "switch", "name": "PDF", "value": false });
    for bad in ["", "Pdf", "1a", "a-b", &"a".repeat(61)] { assert_eq!(owner.status(Method::POST, &all, new(bad)).await, 400, "{bad}"); }
    assert_eq!(owner.status(Method::POST, &all, new("pdf_export")).await, 201);
    assert_eq!(owner.status(Method::POST, &all, new("pdf_export")).await, 409);

    let half = json!({ "version": 1, "name": "PDF", "value": false, "rules": [{ "platforms": ["web"], "percent": 50, "value": true }] });
    assert_eq!(owner.status(Method::PUT, &one, half.clone()).await, 204);
    assert_eq!(owner.status(Method::PUT, &one, half).await, 409, "an old version");
    assert_eq!(owner.status(Method::PUT, &one, json!({ "version": 2, "name": "PDF", "value": 5 })).await, 400);
    let seen = &owner.get("/api/controls").await[0];
    assert_eq!((&seen["version"], &seen["rules"][0]["percent"]), (&json!(2), &json!(50)));
    let history = owner.get(&format!("{one}/history")).await;
    assert_eq!((history.as_array().unwrap().len(), &history[1]["setting"]["rules"]), (2, &json!([])));

    let loaded = dwell_server::controls::load(&s.pg).await.unwrap();
    assert_eq!(loaded[&(app.as_i64().unwrap() as i32)][0].setting.rules[0].percent, 50, "what apps get");
    assert_eq!(owner.status(Method::DELETE, &one, Value::Null).await, 204);
    assert_eq!(owner.get("/api/controls").await, json!([]));
    s.stop().await;
}

#[tokio::test]
async fn feedback_is_read_marked_and_deleted_only_in_ones_own_apps() {
    let s = Server::start().await;
    let mut owner = s.owner().await;
    let mut apps = vec![];
    for name in ["A", "B"] { apps.push(owner.json(Method::POST, "/api/apps", json!({ "name": name, "platforms": ["web"] })).await["id"].as_i64().unwrap() as i32); }
    let ids = [Uuid::new_v4(), Uuid::new_v4()];
    for (app, id) in apps.iter().zip(ids) { sqlx::query("INSERT INTO feedback (app_id, id, install, kind, message, platform, version, country) VALUES ($1, $2, $2, 'idea', 'Hi', 'web', '1', '')").bind(app).bind(id).execute(&s.pg).await.unwrap(); }
    let mut editor = s.member(&mut owner, json!({ "apps": { apps[0].to_string(): "editor" } })).await;
    let seen = editor.get("/api/feedback").await;
    assert_eq!((seen.as_array().unwrap().len(), seen[0]["id"].as_str().unwrap()), (1, ids[0].to_string().as_str()));
    assert_eq!(owner.get("/api/feedback").await.as_array().unwrap().len(), 2);
    assert_eq!(editor.get("/api/apps").await[0]["open_feedback"], 1);
    for (app, id, expected) in [(apps[0], ids[0], 204), (apps[0], ids[1], 404), (apps[1], ids[1], 404)] { assert_eq!(editor.status(Method::PUT, &format!("/api/apps/{app}/feedback/{id}"), json!({ "done": true })).await, expected); }
    assert_eq!((editor.get("/api/feedback").await, editor.get("/api/feedback?done=true").await.as_array().unwrap().len()), (json!([]), 1));
    assert_eq!(editor.status(Method::DELETE, &format!("/api/apps/{}/feedback/{}", apps[0], ids[0]), Value::Null).await, 204);
    assert_eq!(editor.get("/api/feedback?done=true").await, json!([]));
    s.stop().await;
}

/// Counted by hand. ClickHouse is shared between tests, so the app gets a random ID.
#[tokio::test]
async fn numbers_match_a_hand_count() {
    let s = Server::start().await;
    let mut owner = s.owner().await;
    let id = 1_000_000 + (Uuid::new_v4().as_u128() % 1_000_000_000) as i32;
    sqlx::query(sqlx::AssertSqlSafe(format!("ALTER TABLE app ALTER id RESTART WITH {id}"))).execute(&s.pg).await.unwrap();
    owner.json(Method::POST, "/api/apps", json!({ "name": "A", "platforms": ["web", "android"] })).await;
    let ch = ClickHouse::from_env();
    let day = |ago: i64| chrono::Utc::now() - chrono::TimeDelta::days(ago);
    let (anna, ben, cleo) = (Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4());
    // `early` is how many seconds before now, on the day `ago` days back.
    let early = |who: Uuid, ago: i64, early: i64, visit: u128, name: &str, platform: &str, version: &str, country: &str| { let at = (day(ago) - chrono::TimeDelta::seconds(early)).format("%F %T%.3f").to_string();
        json!({ "app": id, "name": name, "ts": at, "corrected": at, "day": day(ago).date_naive(), "event_id": Uuid::new_v4(),
        "install": who, "visitor": who, "session": Uuid::from_u128(visit), "platform": platform, "version": version, "country": country, "region": "", "city": "", "props": "{}" }).to_string() };
    let event = |who, ago, visit, name, platform, version, country| early(who, ago, 0, visit, name, platform, version, country);
    let mut rows = vec![
        event(anna, 0, 1, "open", "web", "2", "DE"), event(anna, 0, 1, "save", "web", "2", "DE"), event(anna, 3, 2, "open", "web", "1", "DE"), event(anna, 4, 3, "open", "web", "1", "FR"), event(anna, 9, 4, "open", "web", "1", "DE"),
        event(ben, 2, 5, "open", "android", "7", ""), early(ben, 2, 90, 5, "save", "android", "7", ""), early(ben, 2, 1200, 5, "save", "android", "7", ""), // 90 seconds, and a break that does not count
        event(cleo, 8, 6, "open", "web", "1", "FR"), event(cleo, 1, 7, "open", "web", "2", "FR")]; // back after exactly 7 days
    rows.push(rows[0].clone()); // sent twice
    ch.insert_events(rows.join("\n")).await.unwrap();
    // Nine more people from one country: with nobody else there, too few to name it.
    ch.insert_events((0..9).map(|i| event(Uuid::new_v4(), 1, 100 + i, "open", "web", "2", "PT")).collect::<Vec<_>>().join("\n")).await.unwrap();

    let o = owner.get("/api/reports?days=7").await;
    assert_eq!(o["all"]["sum"], json!({ "people": 12.0, "fresh": 10.0, "visits": 14.0, "time": 0.0, "most_time": 0.0, "back": [0.0, 50.0, null], "before": { "people": 2.0, "fresh": 2.0, "visits": 2.0, "time": 0.0 } }));
    assert_eq!((&o["now"], &o["recent"].as_array().unwrap().len(), &o["apps"][0]["sum"]), (&json!(1), &4, &o["all"]["sum"]));
    assert_eq!((&o["all"]["days"]["people"], &o["all"]["days"]["fresh"]), (&json!([0.0, 0.0, 1.0, 1.0, 1.0, 10.0, 1.0]), &json!([0.0, 0.0, 0.0, 0.0, 1.0, 9.0, 0.0])));
    let (web, android) = (&o["platforms"][0], &o["platforms"][1]);
    assert_eq!((&web["platform"], &web["sum"]["people"], &android["platform"], &android["sum"]["people"], &android["sum"]["time"]), (&json!("web"), &json!(11.0), &json!("android"), &json!(1.0), &json!(90.0)));
    let only = owner.get(&format!("/api/reports?days=7&app={id}&platform=android")).await;
    assert_eq!((&only["all"]["sum"]["people"], &only["all"]["sum"]["visits"], &only["all"]["sum"]["time"]), (&json!(1.0), &json!(1.0), &json!(90.0)));

    let r = owner.get(&format!("/api/apps/{id}/report?days=7")).await;
    assert_eq!((&r["people"], &r["actions"]), (&json!(12), &json!([{ "name": "open", "people": 12, "times": 14 }, { "name": "save", "people": 2, "times": 3 }])));
    assert_eq!(r["platforms"], json!([{ "platform": "web", "people": 11 }, { "platform": "android", "people": 1 }]));
    assert_eq!(r["versions"], json!([{ "platform": "android", "version": "7", "people": 1 }, { "platform": "web", "version": "2", "people": 11 }]));
    assert_eq!((&r["countries"], &r["small_countries"], &r["unknown_countries"]), (&json!([]), &json!(11), &json!(1)), "each person once, and small places without a name");
    for bad in ["days=8", "platform=web'"] { assert_eq!(owner.status(Method::GET, &format!("/api/apps/{id}/report?{bad}"), Value::Null).await, 400); }
    ch.query(&format!("DELETE FROM events WHERE app = {id}")).await.unwrap();
    ch.query(&format!("DELETE FROM activity WHERE app = {id}")).await.unwrap();
    s.stop().await;
}
