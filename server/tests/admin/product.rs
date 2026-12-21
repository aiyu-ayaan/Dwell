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
    let event = |who: Uuid, ago: i64, visit: u128, name: &str, platform: &str, version: &str, country: &str| json!({ "app": id, "name": name, "ts": day(ago).format("%F %T%.3f").to_string(), "corrected": day(ago).format("%F %T%.3f").to_string(), "day": day(ago).date_naive(), "event_id": Uuid::new_v4(),
        "install": who, "visitor": who, "session": Uuid::from_u128(visit), "platform": platform, "version": version, "country": country, "region": "", "city": "", "props": "{}" }).to_string();
    let mut rows = vec![
        event(anna, 0, 1, "open", "web", "2", "DE"), event(anna, 0, 1, "save", "web", "2", "DE"), event(anna, 3, 2, "open", "web", "1", "DE"), event(anna, 4, 3, "open", "web", "1", "FR"), event(anna, 9, 4, "open", "web", "1", "DE"),
        event(ben, 2, 5, "open", "android", "7", ""), event(cleo, 8, 6, "open", "web", "1", "FR")];
    rows.push(rows[0].clone()); // sent twice
    ch.insert_events(rows.join("\n")).await.unwrap();
    // Nine more people from one country: with nobody else there, too few to name it.
    ch.insert_events((0..9).map(|i| event(Uuid::new_v4(), 1, 100 + i, "open", "web", "2", "PT")).collect::<Vec<_>>().join("\n")).await.unwrap();

    let r = owner.get(&format!("/api/apps/{id}/report?days=7")).await;
    assert_eq!((&r["people"], &r["before"], &r["fresh"], &r["visits"], &r["now"]), (&json!(11), &json!(2), &json!(10), &json!(13), &json!(1)));
    let days = r["days"].as_array().unwrap();
    assert_eq!((days.len(), days[6]["people"].as_u64(), days[6]["visits"].as_u64(), days[0]["people"].as_u64()), (7, Some(1), Some(1), Some(0)));
    assert_eq!(r["actions"], json!([{ "name": "open", "people": 11, "times": 13 }, { "name": "save", "people": 1, "times": 1 }]));
    assert_eq!(r["platforms"], json!([{ "platform": "web", "people": 10 }, { "platform": "android", "people": 1 }]));
    assert_eq!(r["versions"], json!([{ "platform": "android", "version": "7", "people": 1 }, { "platform": "web", "version": "2", "people": 10 }]));
    assert_eq!((&r["countries"], &r["small_countries"], &r["unknown_countries"]), (&json!([]), &json!(10), &json!(1)), "each person once, and small places without a name");
    let web = owner.get(&format!("/api/apps/{id}/report?days=7&platform=android")).await;
    assert_eq!((&web["people"], &web["visits"]), (&json!(1), &json!(1)));
    assert_eq!(owner.get("/api/reports?days=7").await, json!([{ "app": id, "people": 11, "before": 2, "fresh": 10 }]));
    for bad in ["days=8", "platform=web'"] { assert_eq!(owner.status(Method::GET, &format!("/api/apps/{id}/report?{bad}"), Value::Null).await, 400); }
    ch.query(&format!("DELETE FROM events WHERE app = {id}")).await.unwrap();
    ch.query(&format!("DELETE FROM activity WHERE app = {id}")).await.unwrap();
    s.stop().await;
}
