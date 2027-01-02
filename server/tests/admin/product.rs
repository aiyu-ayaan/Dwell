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
    assert_eq!((&seen["version"], &seen["rules"][0]["percent"]), (&json!(2), &json!(50.0)));
    let history = owner.get(&format!("{one}/history")).await;
    assert_eq!((history.as_array().unwrap().len(), &history[1]["setting"]["rules"]), (2, &json!([])));

    let loaded = dwell_server::controls::load(&s.pg).await.unwrap();
    assert_eq!(loaded[&(app.as_i64().unwrap() as i32)][0].setting.rules[0].percent, 50.0, "what apps get");
    // A line from a newer Dwell, seen by an older one.
    assert_eq!(owner.status(Method::POST, &all, new("other")).await, 201);
    sqlx::query("UPDATE control SET rules = '[{\"percent\": 5, \"value\": true, \"moon\": \"full\"}]' WHERE key = 'pdf_export'").execute(&s.pg).await.unwrap();
    let left = dwell_server::controls::load(&s.pg).await.unwrap();
    assert_eq!(left.values().flatten().map(|c| c.key.as_str()).collect::<Vec<_>>(), ["other"], "one that cannot be read does not stop the others");
    assert_eq!(owner.status(Method::DELETE, &format!("{all}/other"), Value::Null).await, 204);
    assert_eq!(owner.status(Method::DELETE, &one, Value::Null).await, 204);
    assert_eq!(owner.get("/api/controls").await, json!([]));
    assert!(dwell_server::controls::load(&s.pg).await.unwrap().is_empty(), "apps no longer get it");
    assert_eq!(owner.status(Method::PUT, &one, json!({ "version": 3, "name": "PDF", "value": true })).await, 404);

    // Brought back as it was, and a new one may take the place of a deleted one.
    let limit = |value: Value| json!({ "key": "limit", "kind": "number", "name": "Limit", "value": value });
    let (all_deleted, limit_path) = (format!("/api/apps/{app}/deleted-controls"), format!("{all}/limit"));
    assert_eq!(owner.status(Method::POST, &all, limit(json!(5))).await, 201);
    assert_eq!(owner.status(Method::POST, &format!("{limit_path}/restore"), Value::Null).await, 404, "it is not deleted");
    assert_eq!(owner.status(Method::DELETE, &limit_path, Value::Null).await, 204);
    assert!(owner.get(&all_deleted).await.as_array().unwrap().iter().any(|c| c["key"] == "limit"));
    assert_eq!(owner.status(Method::POST, &format!("{limit_path}/restore"), Value::Null).await, 204);
    let back = owner.get("/api/controls").await[0].clone();
    assert_eq!((&back["value"], &back["version"], owner.get(&format!("{limit_path}/history")).await.as_array().unwrap().len()), (&json!(5), &json!(3), 1));
    assert_eq!(owner.status(Method::DELETE, &limit_path, Value::Null).await, 204);
    assert_eq!(owner.status(Method::POST, &all, limit(json!(6))).await, 201);
    assert_eq!(owner.get(&format!("{limit_path}/history")).await.as_array().unwrap().len(), 2, "the same kind keeps its history");
    assert_eq!(owner.status(Method::DELETE, &limit_path, Value::Null).await, 204);
    assert_eq!(owner.status(Method::POST, &all, json!({ "key": "limit", "kind": "text", "name": "Limit", "value": "six" })).await, 201);
    assert_eq!(owner.get(&format!("{limit_path}/history")).await.as_array().unwrap().len(), 1, "an old number does not fit a text");
    assert_eq!(owner.status(Method::POST, &all, new("limit")).await, 409);

    // Limits of one app.
    sqlx::query("INSERT INTO control (app_id, key, kind, name, value) SELECT $1, 'c' || n, 'text', 'C', to_jsonb(repeat('a', 328)) FROM generate_series(1, 2999) n").bind(app.as_i64().unwrap() as i32).execute(&s.pg).await.unwrap();
    assert_eq!(owner.status(Method::POST, &all, new("one_more")).await, 400, "3,000 controls");
    assert_eq!(owner.status(Method::PUT, &format!("{all}/c1"), json!({ "version": 1, "name": "C", "value": "a".repeat(20_000) })).await, 400, "1,000,000 characters");
    assert_eq!(owner.status(Method::PUT, &format!("{all}/c1"), json!({ "version": 1, "name": "C", "value": "b" })).await, 204);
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

#[tokio::test]
async fn ratings_count_the_newest_of_each_device() {
    let s = Server::start().await;
    let mut owner = s.owner().await;
    let mut apps = vec![];
    for (name, dev) in [("A", false), ("B", false), ("Test", true)] { apps.push(owner.json(Method::POST, "/api/apps", json!({ "name": name, "platforms": ["web", "android"], "dev": dev })).await["id"].as_i64().unwrap() as i32); }
    let (anna, ben, cleo) = (Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4());
    for (app, install, kind, score, platform, days_ago, done) in [
        (apps[0], anna, "rating", Some(1i16), "web", 50, false), (apps[0], anna, "rating", Some(5), "web", 40, true), // changed her mind, and the team is done with it
        (apps[0], ben, "rating", Some(5), "web", 1, false), (apps[0], cleo, "rating", Some(2), "android", 1, false),
        (apps[0], cleo, "problem", Some(1), "android", 0, false), // not a rating
        (apps[1], anna, "rating", Some(3), "web", 1, false), (apps[2], anna, "rating", Some(1), "web", 1, false)] {
        sqlx::query("INSERT INTO feedback (app_id, id, install, kind, score, message, platform, version, country, received_at, done_at) VALUES ($1, $2, $3, $4, $5, '', $6, '1', '', now() - make_interval(days => $7), CASE WHEN $8 THEN now() END)")
            .bind(app).bind(Uuid::new_v4()).bind(install).bind(kind).bind(score).bind(platform).bind(days_ago).bind(done).execute(&s.pg).await.unwrap();
    }
    let row = |app: i32, platform: &str, score: i32, count: i32, recent: i32| json!({ "app": app, "platform": platform, "score": score, "count": count, "recent": recent });
    let first = [row(apps[0], "android", 2, 1, 1), row(apps[0], "web", 5, 2, 1)];
    assert_eq!(owner.get(&format!("/api/feedback/ratings?app={}", apps[0])).await, json!(first));
    assert_eq!(owner.get("/api/feedback/ratings").await, json!([first[0], first[1], row(apps[1], "web", 3, 1, 1)]), "without the development app");
    assert_eq!(owner.get("/api/feedback/ratings?dev=true").await, json!([row(apps[2], "web", 1, 1, 1)]));
    let mut viewer = s.member(&mut owner, json!({ "apps": { apps[1].to_string(): "viewer" } })).await;
    assert_eq!(viewer.get("/api/feedback/ratings").await, json!([row(apps[1], "web", 3, 1, 1)]), "only ones own apps");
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
    let now = chrono::Utc::now(); // once, so that times with the same distance are the same
    let day = |ago: i64| now - chrono::TimeDelta::days(ago);
    let (anna, ben, cleo) = (Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4());
    // `early` is how many seconds before now, on the day `ago` days back.
    let early = |who: Uuid, ago: i64, early: i64, visit: u128, name: &str, platform: &str, version: &str, country: &str| { let at = (day(ago) - chrono::TimeDelta::seconds(early)).format("%F %T%.3f").to_string();
        json!({ "app": id, "name": name, "ts": at, "corrected": at, "day": day(ago).date_naive(), "event_id": Uuid::new_v4(),
        "install": who, "visitor": who, "session": Uuid::from_u128(visit), "platform": platform, "version": version, "country": country, "region": "", "city": "", "props": "{}" }).to_string() };
    let event = |who, ago, visit, name, platform, version, country| early(who, ago, 0, visit, name, platform, version, country);
    // Yesterday's are a minute younger than a day. On the exact edge they would be recent or not by chance.
    let mut rows = vec![
        event(anna, 0, 1, "open", "web", "2", "DE"), event(anna, 0, 1, "save", "web", "2", "DE"), event(anna, 3, 2, "open", "web", "1", "DE"), event(anna, 4, 3, "open", "web", "1", "FR"), event(anna, 9, 4, "open", "web", "1", "DE"),
        event(ben, 2, 5, "open", "android", "7", ""), early(ben, 2, 90, 5, "save", "android", "7", ""), early(ben, 2, 1200, 5, "save", "android", "7", ""), // 90 seconds, and a break that does not count
        event(cleo, 8, 6, "open", "web", "1", "FR"), early(cleo, 1, -60, 7, "open", "web", "2", "FR")]; // back after exactly 7 days
    rows.push(rows[0].clone()); // sent twice
    ch.insert_events(rows.join("\n")).await.unwrap();
    // Nine more people from one country: with nobody else there, too few to name it.
    ch.insert_events((0..9).map(|i| early(Uuid::new_v4(), 1, -60, 100 + i, "open", "web", "2", "PT")).collect::<Vec<_>>().join("\n")).await.unwrap();

    let o = owner.get("/api/reports?days=7").await;
    assert_eq!(o["all"]["sum"], json!({ "people": 12.0, "signed_in": 0.0, "fresh": 10.0, "visits": 14.0, "time": 0.0, "most_time": 0.0, "average_time": 90.0 / 14.0, "back": [0.0, 50.0, null], "back_same": [0.0, 50.0, null], "before": { "people": 2.0, "fresh": 2.0, "visits": 2.0, "time": 0.0 } }));
    assert_eq!((&o["now"], &o["recent"].as_array().unwrap().len(), &o["apps"][0]["sum"]), (&json!(1), &4, &o["all"]["sum"]));
    assert_eq!((&o["all"]["days"]["people"], &o["all"]["days"]["fresh"]), (&json!([0.0, 0.0, 1.0, 1.0, 1.0, 10.0, 1.0]), &json!([0.0, 0.0, 0.0, 0.0, 1.0, 9.0, 0.0])));
    let (web, android) = (&o["platforms"][0], &o["platforms"][1]);
    assert_eq!((&web["platform"], &web["sum"]["people"], &android["platform"], &android["sum"]["people"], &android["sum"]["time"]), (&json!("web"), &json!(11.0), &json!("android"), &json!(1.0), &json!(90.0)));
    let only = owner.get(&format!("/api/reports?days=7&app={id}&platform=android")).await;
    assert_eq!((&only["all"]["sum"]["people"], &only["all"]["sum"]["visits"], &only["all"]["sum"]["time"]), (&json!(1.0), &json!(1.0), &json!(90.0)));

    let r = owner.get("/api/reports/usage?days=7").await;
    assert_eq!((&r["people"], &r["app_people"], &r["life"]), (&json!(12), &json!([{ "app": id, "people": 12 }]), &json!({ "fresh": 10, "known": 2, "back": 0, "quiet": 0 })));
    assert_eq!(r["normal_day"], json!(14.0 / 7.0));
    assert_eq!(r["actions"], json!([{ "app": id, "name": "open", "platforms": ["web", "android"], "people": 12, "times": 14, "people_before": 2, "days": [0, 0, 1, 1, 1, 10, 1] }, { "app": id, "name": "save", "platforms": ["web", "android"], "people": 2, "times": 3, "people_before": 0, "days": [0, 0, 0, 0, 1, 0, 1] }]));
    assert_eq!(r["versions"], json!([{ "app": id, "platform": "web", "version": "2", "people": 11 }, { "app": id, "platform": "android", "version": "7", "people": 1 }]));
    let weeks = r["weeks"].as_array().unwrap();
    assert_eq!(weeks.iter().map(|w| w["people"].as_u64().unwrap()).sum::<u64>(), 12, "everybody started in one week");

    // Ben saved and opened later. Anna did both at the same moment, which is no order.
    let steps = |s: &str, hours: u32| format!("/api/reports/funnel?app={id}&days=7&hours={hours}&steps={}", s.replace('"', "%22").replace(' ', "%20").replace('\'', "%27"));
    assert_eq!(owner.get(&steps(r#"["save","open"]"#, 1)).await, json!([2, 1]));
    assert_eq!(owner.get(&steps(r#"["it's ) one","open"]"#, 1)).await, json!([0, 0]), "a name is text and never SQL");
    for bad in [steps(r#"["open"]"#, 1), steps(r#"["open","save"]"#, 0), steps("open", 1)] { assert_eq!(owner.status(Method::GET, &bad, Value::Null).await, 400, "{bad}"); }

    let d = owner.get("/api/reports/devices?days=7").await;
    assert_eq!(d["platforms"], json!([{ "path": ["web"], "people": 11 }, { "path": ["android"], "people": 1 }]));
    assert!(d["actions"].as_array().unwrap().contains(&json!({ "app": id, "platform": "web", "name": "open", "people": 11.0 })));
    let places = owner.get("/api/reports/places?days=7").await;
    assert_eq!(places, json!({ "places": [], "small": 11, "unknown": 1 }), "each person once, and small places without a name");
    assert_eq!(owner.get("/api/reports/places?days=7&small=true").await, json!({ "places": [], "small": 11, "unknown": 1, "small_places": ["DE", "FR", "PT"] }), "their names when asked, without a number for each");
    assert!(owner.get("/api/reports/places?days=7&small=true&country=PT").await.get("small_places").is_none(), "never cities");
    assert_eq!(owner.status(Method::GET, "/api/reports/places?country=de'", Value::Null).await, 400);

    let people = owner.get("/api/people?days=7").await;
    assert_eq!((people.as_array().unwrap().len(), &people[0]["visitor"], &people[0]["days"], &people[0]["visits"]), (12, &json!(anna), &json!(3), &json!(3)));
    assert_eq!(owner.get(&format!("/api/people?days=7&q={}", &ben.to_string()[..8])).await.as_array().unwrap().len(), 1);
    assert_eq!(owner.get("/api/people?q=%27%20OR%201").await, json!([]));

    sqlx::query("INSERT INTO feedback (app_id, id, install, kind, message, platform, version, country) VALUES ($1, $2, $3, 'idea', 'From Ben', 'android', '7', '')").bind(id).bind(Uuid::new_v4()).bind(ben).execute(&s.pg).await.unwrap();
    let one = format!("/api/apps/{id}/people/{ben}");
    let shown = owner.get(&format!("{one}?days=7")).await;
    assert_eq!((shown["events"].as_array().unwrap().len(), &shown["days"][0]["minutes"], &shown["feedback"][0]["message"], &shown["devices"][0]["version"]), (3, &json!(1.5), &json!("From Ben"), &json!("7")));
    assert_eq!(owner.get(&format!("{one}/export")).await["events"].as_array().unwrap().len(), 3);
    assert_eq!(owner.status(Method::DELETE, &one, json!({ "confirm": "wrong" })).await, 400);
    assert_eq!(owner.status(Method::DELETE, &one, json!({ "confirm": ben.to_string()[..8] })).await, 204);
    assert_eq!(owner.status(Method::GET, &one, Value::Null).await, 404);
    assert_eq!((owner.get("/api/feedback").await, owner.get("/api/reports?days=7").await["all"]["sum"]["people"].clone()), (json!([]), json!(11.0)));
    for bad in ["days=8", "platform=web'"] { assert_eq!(owner.status(Method::GET, &format!("/api/reports/usage?{bad}"), Value::Null).await, 400); }

    // Who gets what: counted in ClickHouse, and compared with what each device is told.
    assert_eq!(owner.status(Method::POST, &format!("/api/apps/{id}/controls"), json!({ "key": "beta", "kind": "switch", "name": "Beta", "value": false })).await, 201);
    let half = json!({ "name": "Beta", "value": false, "share_group": "new_look", "rules": [{ "platforms": ["web"], "percent": 12.5, "value": true }, { "platforms": ["web"], "percent": 50, "value": true }] });
    let preview = owner.json(Method::POST, &format!("/api/apps/{id}/controls/beta/preview"), half.clone()).await;
    let control: dwell_server::controls::Setting = serde_json::from_value(half).unwrap();
    let installs: Vec<Uuid> = ch.query(&format!("SELECT DISTINCT install FROM events WHERE app = {id} AND platform = 'web' FORMAT TSV")).await.unwrap().lines().map(|l| l.parse().unwrap()).collect();
    let on = installs.iter().filter(|i| control.value_for("beta", &dwell_server::controls::Who::seen(dwell_contract::Platform::Web, "2", ""), **i) == Some(json!(true))).count();
    let sum = |v: bool| preview.as_array().unwrap().iter().filter(|p| p["value"] == json!(v)).map(|p| p["people"].as_u64().unwrap()).sum::<u64>() as usize;
    assert_eq!((sum(true), sum(false)), (on, installs.len() - on));
    let one_country = json!({ "name": "Beta", "value": false, "rules": [{ "countries": ["DE"], "percent": 100, "value": true }] });
    assert!(owner.json(Method::POST, &format!("/api/apps/{id}/controls/beta/preview"), one_country).await.as_array().unwrap().iter().all(|p| p["people"].as_u64().is_none_or(|n| n >= 10)));
    assert_eq!(owner.status(Method::DELETE, &format!("/api/apps/{id}/controls/beta"), Value::Null).await, 204);

    // The whole app, with everything in both databases.
    let path = format!("/api/apps/{id}");
    assert_eq!(owner.get(&format!("{path}/size")).await, json!({ "events": 16, "people": 11, "feedback": 0, "controls": 0, "keys": 1 }));
    assert_eq!(owner.status(Method::DELETE, &path, json!({ "confirm": "a" })).await, 400);
    assert_eq!(owner.status(Method::DELETE, &path, json!({ "confirm": "A" })).await, 204);
    assert_eq!(owner.get("/api/apps").await, json!([]));
    for table in ["events", "activity", "visits", "links"] { assert_eq!(ch.query(&format!("SELECT count() FROM {table} WHERE app = {id}")).await.unwrap().trim(), "0", "{table}"); }
    s.stop().await;
}

/// A visit as a library sends it. What it sends by itself fills the time, and is nothing that somebody did.
#[tokio::test]
async fn what_a_library_sends_by_itself_counts_as_time_only() {
    let s = Server::start().await;
    let mut owner = s.owner().await;
    let id = 1_000_000 + (Uuid::new_v4().as_u128() % 1_000_000_000) as i32;
    sqlx::query(sqlx::AssertSqlSafe(format!("ALTER TABLE app ALTER id RESTART WITH {id}"))).execute(&s.pg).await.unwrap();
    owner.json(Method::POST, "/api/apps", json!({ "name": "A", "platforms": ["desktop"] })).await;
    let (ch, who, visit, end) = (ClickHouse::from_env(), Uuid::new_v4(), Uuid::new_v4(), chrono::Utc::now());
    let event = |second: i64, name: &str, props: Value| { let at = (end - chrono::TimeDelta::seconds(620 - second)).format("%F %T%.3f").to_string();
        json!({ "app": id, "name": name, "ts": at, "corrected": at, "day": end.date_naive(), "event_id": Uuid::new_v4(), "install": who, "visitor": who, "session": visit, "platform": "desktop", "version": "1", "country": "", "region": "", "city": "", "props": props.to_string() }).to_string() };
    let mut rows = vec![event(0, "app_opened", json!({})), event(240, "app_active", json!({})), event(480, "app_active", json!({})), event(600, "save", json!({ "format": "pdf" })), event(620, "app_closed", json!({})),
        event(620, "events_dropped", json!({ "full": 3, "refused": 1, "invalid": 0 }))];
    rows.push(rows[5].clone()); // sent twice
    ch.insert_events(rows.join("\n")).await.unwrap();

    let sum = owner.get("/api/reports?days=7").await;
    assert_eq!((&sum["all"]["sum"]["people"], &sum["all"]["sum"]["visits"], &sum["all"]["sum"]["time"]), (&json!(1.0), &json!(1.0), &json!(620.0)));
    let names = |list: &Value| { let mut n: Vec<_> = list.as_array().unwrap().iter().map(|a| a["name"].as_str().unwrap().to_owned()).collect(); n.sort(); n };
    let usage = owner.get("/api/reports/usage?days=7").await;
    assert_eq!((names(&usage["actions"]), &usage["lost"]), (vec!["app_opened".into(), "save".into()], &json!(4)));
    let person = owner.get(&format!("/api/apps/{id}/people/{who}?days=7")).await;
    for list in [&sum["recent"], &owner.get("/api/reports/devices?days=7").await["actions"], &person["events"]] { assert_eq!(names(list), ["app_opened", "save"]); }
    let fields = owner.get(&format!("/api/apps/{id}/fields")).await;
    assert_eq!(fields.as_array().unwrap().iter().map(|f| f["key"].as_str().unwrap()).collect::<Vec<_>>(), ["format"]);
    assert_eq!(owner.status(Method::DELETE, &format!("/api/apps/{id}"), json!({ "confirm": "A" })).await, 204);
    s.stop().await;
}

/// The table of visits puts rows together later. Until then a visit can be in two rows, and its time must be the same.
#[tokio::test]
async fn time_counts_a_visit_in_halves_once_and_two_devices_at_once_once() {
    let s = Server::start().await;
    let mut owner = s.owner().await;
    let id = 1_000_000 + (Uuid::new_v4().as_u128() % 1_000_000_000) as i32;
    sqlx::query(sqlx::AssertSqlSafe(format!("ALTER TABLE app ALTER id RESTART WITH {id}"))).execute(&s.pg).await.unwrap();
    owner.json(Method::POST, "/api/apps", json!({ "name": "A", "platforms": ["web", "android"] })).await;
    let (ch, who) = (ClickHouse::from_env(), Uuid::new_v4());
    let noon = (chrono::Utc::now().date_naive() - chrono::Days::new(1)).and_hms_opt(12, 0, 0).unwrap();
    let rows = |visit: u128, platform: &str, seconds: &[i64]| seconds.iter().map(|at| { let at = (noon + chrono::TimeDelta::seconds(*at)).format("%F %T%.3f").to_string();
        json!({ "app": id, "name": "open", "ts": at, "corrected": at, "day": noon.date(), "event_id": Uuid::new_v4(), "install": who, "visitor": who, "session": Uuid::from_u128(visit), "platform": platform, "version": "1", "country": "", "region": "", "city": "", "props": "{}" }).to_string() }).collect::<Vec<_>>().join("\n");
    // On the web 0 to 200 and, after a long break, 1000 to 1100: 300 seconds. On the phone 100 to 250, of which 50 are not on the web too.
    for half in [rows(1, "web", &[0, 200, 1100]), rows(1, "web", &[100, 1000]), rows(2, "android", &[100, 250])] { ch.insert_events(half).await.unwrap(); }
    let o = owner.get(&format!("/api/reports?days=7&app={id}")).await;
    assert_eq!((&o["all"]["sum"]["time"], &o["platforms"][0]["sum"]["time"], &o["platforms"][1]["sum"]["time"], &o["all"]["sum"]["visits"]), (&json!(350.0), &json!(300.0), &json!(150.0), &json!(2.0)));
    let r = owner.get(&format!("/api/reports/usage?days=7&app={id}")).await;
    assert_eq!((&r["actions"][0]["people"], &r["actions"][0]["times"], &r["actions"][0]["platforms"]), (&json!(1), &json!(7), &json!(["web", "android"])));
    // What people did is kept as bits, 64 in a number. 71 names need two numbers.
    ch.insert_events((0..70).map(|i| rows(2, "android", &[250]).replace("\"open\"", &format!("\"n{i}\""))).collect::<Vec<_>>().join("\n")).await.unwrap();
    let actions = owner.get(&format!("/api/reports/usage?days=7&app={id}")).await["actions"].as_array().unwrap().clone();
    // A name can reach the visits just after the list of names was read. The report then leaves it out instead of failing.
    ch.query(&format!("INSERT INTO visits (app, day, visitor, session, platform, names) SELECT app, day, visitor, session, platform, ['later'] FROM events WHERE app = {id} LIMIT 1")).await.unwrap();
    assert_eq!(owner.get(&format!("/api/reports/usage?days=7&app={id}")).await["actions"].as_array().unwrap().len(), 71);
    assert_eq!((actions.len(), actions.iter().all(|a| a["people"] == 1 && a["days"][5] == 1 && a["platforms"].as_array().unwrap().contains(&json!("android")))), (71, true));
    assert_eq!(owner.status(Method::DELETE, &format!("/api/apps/{id}"), json!({ "confirm": "A" })).await, 204);
    s.stop().await;
}

#[tokio::test]
async fn an_app_can_be_changed_and_a_new_one_can_begin_with_its_controls() {
    let s = Server::start().await;
    let mut owner = s.owner().await;
    let first = owner.json(Method::POST, "/api/apps", json!({ "name": "A", "platforms": ["web", "desktop"] })).await["id"].clone();
    let path = format!("/api/apps/{first}");
    let form = |icon: Value, platforms: Value| json!({ "name": "Notes", "platforms": platforms, "icon": icon, "location_detail": "country", "shares_accounts": true });
    for bad in ["http://a.example/i.png", "javascript:alert(1)", "https://u:p@a.example/", "data:image/svg+xml;base64,AAAA", "data:image/png;base64,\"><b>", "data:image/png;base64,"] { assert_eq!(owner.status(Method::PUT, &path, form(json!(bad), json!(["web", "desktop"]))).await, 400, "{bad}"); }
    assert_eq!(owner.status(Method::PUT, &path, form(json!(format!("data:image/png;base64,{}", "A".repeat(100_000))), json!(["web", "desktop"]))).await, 400, "too big");
    assert_eq!(owner.status(Method::PUT, &path, form(Value::Null, json!(["web"]))).await, 400, "a platform has numbers");
    for icon in ["https://a.example/i.png", "data:image/png;base64,iVBORw0KGgo="] { assert_eq!(owner.status(Method::PUT, &path, form(json!(icon), json!(["android", "web", "desktop"]))).await, 204); }
    let app = &owner.get("/api/apps").await[0];
    assert_eq!((&app["name"], &app["platforms"], &app["location_detail"], &app["shares_accounts"], &app["icon"]), (&json!("Notes"), &json!(["web", "desktop", "android"]), &json!("country"), &json!(true), &json!("data:image/png;base64,iVBORw0KGgo=")));

    let rules = json!([{ "platforms": ["web"], "percent": 50, "value": 5 }, { "platforms": ["android", "web"], "percent": 100, "value": 6 }, { "platforms": [], "percent": 10, "value": 7 }]);
    assert_eq!(owner.status(Method::POST, &format!("{path}/controls"), json!({ "key": "limit", "kind": "number", "name": "Limit", "about": "The biggest file", "unit": "MB", "value": 1, "rules": rules })).await, 201);
    let second = owner.json(Method::POST, "/api/apps", json!({ "name": "B", "platforms": ["android"], "copy_controls_from": first })).await["id"].clone();
    let copied = owner.get("/api/controls").await.as_array().unwrap().iter().find(|c| c["app"] == second).unwrap().clone();
    assert_eq!((&copied["about"], &copied["unit"], copied["rules"].as_array().unwrap().len(), &copied["rules"][0]["platforms"]), (&json!("The biggest file"), &json!("MB"), 2, &json!(["android"])));

    // While an app has one platform, a line about versions does not name it. With a second one it has to.
    let b = format!("/api/apps/{second}");
    let old = json!({ "key": "old", "kind": "switch", "name": "Old", "value": true, "rules": [{ "below": "2.0", "percent": 100, "value": false }] });
    assert_eq!(owner.status(Method::POST, &format!("{b}/controls"), old).await, 201);
    assert_eq!(owner.status(Method::PUT, &b, json!({ "name": "B", "platforms": ["web", "android"], "location_detail": "country", "shares_accounts": false })).await, 204);
    let old = owner.get("/api/controls").await.as_array().unwrap().iter().find(|c| c["key"] == "old").unwrap().clone();
    assert_eq!((&old["rules"][0]["platforms"], &old["version"]), (&json!(["android"]), &json!(2)));
    s.stop().await;
}

/// Counted by hand. ClickHouse is shared between tests, so the app gets a random ID.
#[tokio::test]
async fn fields_are_found_described_and_counted() {
    let s = Server::start().await;
    let mut owner = s.owner().await;
    let id = 1_000_000 + (Uuid::new_v4().as_u128() % 1_000_000_000) as i32;
    sqlx::query(sqlx::AssertSqlSafe(format!("ALTER TABLE app ALTER id RESTART WITH {id}"))).execute(&s.pg).await.unwrap();
    owner.json(Method::POST, "/api/apps", json!({ "name": "A", "platforms": ["web", "android"] })).await;
    let ch = ClickHouse::from_env();
    let (at, today) = { let now = chrono::Utc::now(); (now.format("%F %T%.3f").to_string(), now.date_naive()) };
    let event = |who: Uuid, name: &str, platform: &str, props: Value| json!({ "app": id, "name": name, "ts": at, "corrected": at, "day": today, "event_id": Uuid::new_v4(), "install": who, "visitor": who, "session": who,
        "platform": platform, "version": "1", "country": "", "region": "", "city": "", "props": props.to_string() }).to_string();
    let (anna, ben) = (Uuid::new_v4(), Uuid::new_v4());
    let mut rows = vec![
        event(anna, "export", "web", json!({ "format": "pdf", "pages": 2, "mix": 1 })), event(anna, "export", "web", json!({ "format": "pdf", "pages": 4, "mix": "x" })), event(anna, "import", "web", json!({ "format": "it's \"a\" ä" })),
        event(ben, "export", "android", json!({ "format": "pdf", "pages": 12.5, "nothing": null, "tags": ["a"] })), event(ben, "open", "android", json!({}))];
    rows.push(rows[0].clone()); // sent twice
    ch.insert_events(rows.join("\n")).await.unwrap();

    let all = format!("/api/apps/{id}/fields");
    let found = owner.get(&all).await;
    let brief: Vec<_> = found.as_array().unwrap().iter().map(|f| (f["key"].as_str().unwrap(), f["kind"].as_str().unwrap(), f["people"].as_u64().unwrap())).collect();
    assert_eq!(brief, [("format", "text", 2), ("pages", "number", 2), ("mix", "mixed", 1), ("tags", "json", 1)]);
    assert_eq!((&found[0]["events"], &found[0]["described"]), (&json!(["export", "import"]), &json!(false)));

    let field = |more: &str| format!("/api/reports/field?app={id}&days=7&key={more}");
    assert_eq!(owner.get(&field("format")).await, json!({ "people": 2, "times": 4, "different": 2, "numbers": null, "values": [{ "value": "pdf", "people": 2, "times": 3 }, { "value": "it's \"a\" ä", "people": 1, "times": 1 }] }));
    let pages = owner.get(&field("pages")).await;
    assert_eq!(pages["numbers"], json!({ "low": 2.0, "typical": 4.0, "average": 18.5 / 3.0, "high": 12.5, "total": 18.5 }));
    assert_eq!(owner.get(&field("mix")).await["numbers"], Value::Null, "a text among numbers has no average");
    assert_eq!(owner.get(&field("format&event=import")).await["times"], 1);
    assert_eq!(owner.get(&field("pages&platform=android")).await["numbers"]["average"], 12.5);
    for nobody in ["missing", "x%27)%20OR%201=1%20--", "format&event=%27%20OR%201"] { assert_eq!(owner.get(&field(nobody)).await, json!({ "people": 0, "times": 0, "different": 0, "numbers": null, "values": [] }), "{nobody}"); }

    // The same rows as one event: the copy counts once, and the days end today.
    let export = owner.get(&format!("/api/reports/event?app={id}&days=7&name=export")).await;
    assert_eq!((&export["everyone"], &export["all"]["people"], &export["all"]["times"], &export["all"]["before"]), (&json!(2), &json!(2), &json!(3), &json!({ "people": 0, "times": 0 })));
    assert_eq!((&export["days"][6], &export["all"]["days"]["times"]), (&json!(today), &json!([0, 0, 0, 0, 0, 0, 3])));
    let on: Vec<_> = export["platforms"].as_array().unwrap().iter().map(|p| (p["platform"].as_str().unwrap(), p["people"].as_u64().unwrap(), p["times"].as_u64().unwrap())).collect();
    assert_eq!(on, [("web", 1, 2), ("android", 1, 1)]);
    // Split by a field: the most common value first, and a value with its own days.
    let split = owner.get(&format!("/api/reports/event?app={id}&days=7&name=export&by=format")).await["values"].clone();
    assert_eq!(split, json!([{ "value": "pdf", "people": 2, "times": 3, "days": { "people": [0, 0, 0, 0, 0, 0, 2], "times": [0, 0, 0, 0, 0, 0, 3] } }]));
    let pages = owner.get(&format!("/api/reports/event?app={id}&days=7&name=export&by=pages")).await["values"].clone();
    assert_eq!(pages.as_array().unwrap().iter().map(|v| v["people"].as_u64().unwrap()).collect::<Vec<_>>(), [1, 1, 1]);
    assert_eq!((&export["values"], &owner.get(&format!("/api/reports/event?app={id}&days=7&name=export&by=x%27")).await["values"]), (&json!([]), &json!([])));
    assert_eq!(owner.get(&format!("/api/reports/event?app={id}&days=7&name=x%27%20OR%201=1")).await["all"]["times"], 0);
    assert_eq!(owner.status(Method::GET, "/api/reports/event?name=export", Value::Null).await, 400, "one app at a time");

    for bad in [json!({ "name": " " }), json!({ "name": "a".repeat(101) }), json!({ "name": "A", "unit": "u".repeat(21) }), json!({ "name": "a\0" })] { assert_eq!(owner.status(Method::PUT, &format!("{all}/pages"), bad.clone()).await, 400, "{bad}"); }
    assert_eq!(owner.status(Method::PUT, &format!("{all}/pages"), json!({ "name": "Pages", "unit": "pages" })).await, 204);
    assert_eq!(owner.status(Method::PUT, &format!("{all}/later%2Fon"), json!({ "name": "Later" })).await, 204, "a name can hold any sign");
    let named = owner.get(&all).await;
    assert_eq!((&named[1]["name"], &named[1]["unit"], &named[4]["key"], &named[4]["kind"]), (&json!("Pages"), &json!("pages"), &json!("later/on"), &Value::Null));
    assert_eq!(owner.get(&format!("/api/apps/{id}/people/{anna}?days=7")).await["fields"].as_array().unwrap().len(), 2);
    assert_eq!(owner.status(Method::DELETE, &format!("{all}/pages"), Value::Null).await, 204);
    assert_eq!(owner.get(&all).await[1]["described"], false, "the numbers stay");
    assert_eq!(owner.status(Method::DELETE, &format!("/api/apps/{id}"), json!({ "confirm": "A" })).await, 204);
    s.stop().await;
}

/// The story of Anna: web and Android, signed in on both. Ben shares her computer, and Cleo never signs in.
/// Counted by hand. ClickHouse is shared between tests, so the app gets a random ID.
#[tokio::test]
async fn a_person_who_signs_in_counts_once_on_all_devices() {
    use dwell_contract::{Identify, Platform};
    use dwell_server::identity::{self, Refused};
    let s = Server::start().await;
    let mut owner = s.owner().await;
    let id = 1_000_000 + (Uuid::new_v4().as_u128() % 1_000_000_000) as i32;
    sqlx::query(sqlx::AssertSqlSafe(format!("ALTER TABLE app ALTER id RESTART WITH {id}"))).execute(&s.pg).await.unwrap();
    for name in ["A", "B"] { assert_eq!(owner.json(Method::POST, "/api/apps", json!({ "name": name, "platforms": ["web", "android"], "shares_accounts": true })).await["id"].as_i64().unwrap(), if name == "A" { id.into() } else { i64::from(id) + 1 }); }
    let ch = ClickHouse::from_env();
    let (computer, phone, tablet) = (Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4());
    let (anna_web, anna_phone, ben, cleo, anna_in_b) = (Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4());
    let now = chrono::Utc::now();
    // Three days ago at noon, and nine days ago: the minutes are the same whatever the time is now.
    let event = |app: i32, install: Uuid, visitor: Uuid, ago: i64, second: i64, platform: &str| { let day = (now - chrono::TimeDelta::days(ago)).date_naive(); let at = (day.and_hms_opt(12, 0, 0).unwrap() + chrono::TimeDelta::seconds(second)).format("%F %T%.3f").to_string();
        json!({ "app": app, "name": "open", "ts": at, "corrected": at, "day": day, "event_id": Uuid::new_v4(), "install": install, "visitor": visitor, "session": visitor, "platform": platform, "version": "1", "country": "DE", "region": "", "city": "", "props": "{\"format\":\"pdf\"}" }).to_string() };
    ch.insert_events([
        // Anna uses both from second 0 to 100 and 50 to 200: 100 and 150 seconds, together 200.
        event(id, computer, anna_web, 3, 0, "web"), event(id, computer, anna_web, 3, 100, "web"), event(id, phone, anna_phone, 3, 50, "android"), event(id, phone, anna_phone, 3, 200, "android"),
        event(id, phone, anna_phone, 9, 0, "android"), event(id, computer, ben, 3, 0, "web"), event(id, tablet, cleo, 3, 0, "android"), event(id + 1, computer, anna_in_b, 3, 0, "web")].join("\n")).await.unwrap();
    let sum = |o: &Value| (o["people"].as_f64().unwrap(), o["signed_in"].as_f64().unwrap(), o["fresh"].as_f64().unwrap(), o["most_time"].as_f64().unwrap());
    let overview = format!("/api/reports?days=7&app={id}");
    assert_eq!(sum(&owner.get(&overview).await["all"]["sum"]), (4.0, 0.0, 3.0, 150.0), "nobody signed in yet");

    let who = |install, visitor, platform| Identify { install, visitor, platform, token: String::new() };
    let mut links = vec![];
    for (app, user, who) in [(id, "anna", who(computer, anna_web, Platform::Web)), (id, "anna", who(phone, anna_phone, Platform::Android)), (id, "ben", who(computer, ben, Platform::Web)), (id + 1, "anna", who(computer, anna_in_b, Platform::Web)), (id, "anna", who(computer, anna_web, Platform::Web))] {
        links.push(identity::link(&s.pg, app, user, &who).await.unwrap());
    }
    assert_eq!((links[0].person == links[1].person, links[0].person == links[2].person, links[0].person == links[3].person, links[0] == links[4]), (true, false, true, true));
    assert!(matches!(identity::link(&s.pg, id, "ben", &who(computer, anna_web, Platform::Web)).await, Err(Refused::Taken)), "the first link stays");
    assert!(matches!(identity::link(&s.pg, id, "dora", &who(Uuid::new_v4(), Uuid::new_v4(), Platform::Desktop)).await, Err(Refused::Platform)));
    assert_eq!(sqlx::query_scalar::<_, i64>("SELECT count(*) FROM person WHERE app_id = $1").bind(id).fetch_one(&s.pg).await.unwrap(), 2, "nothing stays of what was refused");
    ch.insert_links(links.iter().map(|l| serde_json::to_string(l).unwrap()).collect::<Vec<_>>().join("\n")).await.unwrap();

    // The same events, from before the sign-in. Anna is not new, because her phone was here 9 days ago.
    let o = owner.get(&overview).await;
    assert_eq!(sum(&o["all"]["sum"]), (3.0, 2.0, 2.0, 200.0), "Anna, Ben and Cleo");
    let on: Vec<_> = o["platforms"].as_array().unwrap().iter().map(|p| (p["platform"].as_str().unwrap(), p["sum"]["people"].as_f64().unwrap(), p["sum"]["most_time"].as_f64().unwrap())).collect();
    assert_eq!(on, [("web", 2.0, 100.0), ("android", 2.0, 150.0)]);
    assert_eq!(sum(&owner.get("/api/reports?days=7").await["all"]["sum"]).0, 3.0, "Anna is one person in both apps");
    let usage = owner.get("/api/reports/usage?days=7").await;
    assert_eq!((&usage["people"], &usage["life"]), (&json!(3), &json!({ "fresh": 2, "known": 1, "back": 0, "quiet": 0 })));
    assert_eq!(owner.get(&format!("/api/reports/devices?days=7&app={id}")).await["platforms"].as_array().unwrap().iter().map(|p| p["path"].as_array().unwrap().len()).max(), Some(2), "she uses two");
    assert_eq!(owner.get(&format!("/api/reports/field?days=7&app={id}&key=format")).await["people"], 3);

    // One page with both devices, also through an old address with one of her visitors.
    let anna = links[0].person;
    for number in [anna, anna_phone] {
        let shown = owner.get(&format!("/api/apps/{id}/people/{number}?days=7")).await;
        assert_eq!((&shown["user"], shown["devices"].as_array().unwrap().len(), shown["events"].as_array().unwrap().len(), shown["days"].as_array().unwrap().len()), (&json!("anna"), 2, 4, 2));
        assert_eq!((shown["minutes"].as_f64().unwrap() * 60.0).round(), 200.0);
    }
    let found = owner.get(&format!("/api/people?days=7&app={id}&q=ANN")).await;
    assert_eq!((found.as_array().unwrap().len(), &found[0]["user"], &found[0]["platforms"]), (1, &json!("anna"), &json!(["web", "android"])));
    assert_eq!(owner.get(&format!("/api/people?days=7&app={id}")).await.as_array().unwrap().len(), 3);
    assert_eq!(owner.get(&format!("/api/apps/{id}/people/{anna}/export")).await["events"].as_array().unwrap().len(), 5);

    // Deleting her takes both devices, and leaves Ben his link on the shared computer.
    assert_eq!(owner.status(Method::DELETE, &format!("/api/apps/{id}/people/{anna}"), json!({ "confirm": anna.to_string()[..8] })).await, 204);
    assert_eq!(sum(&owner.get(&overview).await["all"]["sum"]).0, 2.0);
    assert_eq!(sqlx::query_as::<_, (i64, i64)>("SELECT (SELECT count(*) FROM person WHERE app_id = $1), (SELECT count(*) FROM visitor WHERE app_id = $1)").bind(id).fetch_one(&s.pg).await.unwrap(), (1, 1));
    for (app, name) in [(id, "A"), (id + 1, "B")] { assert_eq!(owner.status(Method::DELETE, &format!("/api/apps/{app}"), json!({ "confirm": name })).await, 204); }
    s.stop().await;
}

#[tokio::test]
async fn development_apps_are_never_counted_with_the_others() {
    let s = Server::start().await;
    let mut owner = s.owner().await;
    // A request without the new fields, as before there were development apps.
    let old = owner.json(Method::POST, "/api/apps", json!({ "name": "Old", "platforms": ["web"] })).await;
    assert_eq!(old["dev_app"], Value::Null);
    assert_eq!(owner.status(Method::POST, &format!("/api/apps/{}/controls", old["id"]), json!({ "key": "a", "kind": "switch", "name": "A", "value": true })).await, 201);
    let made = owner.json(Method::POST, "/api/apps", json!({ "name": "Notes", "platforms": ["web"], "dev_app": true, "copy_controls_from": old["id"] })).await;
    let (live, dev) = (made["id"].clone(), made["dev_app"]["id"].clone());
    assert_ne!(made["key"], made["dev_app"]["key"]);
    let apps = owner.get("/api/apps").await;
    assert_eq!(apps.as_array().unwrap().iter().map(|a| (a["name"].as_str().unwrap(), a["dev"].as_bool().unwrap())).collect::<Vec<_>>(), [("Old", false), ("Notes", false), ("Notes (dev)", true)]);
    let of = |list: Value| list.as_array().unwrap().iter().map(|c| c["app"].clone()).collect::<Vec<_>>();
    assert_eq!(of(owner.get("/api/controls").await), [old["id"].clone(), live.clone()]);
    assert_eq!(of(owner.get("/api/controls?dev=true").await), std::slice::from_ref(&dev));

    // A change from a page that does not know the field keeps it, and any app can be turned into one.
    let path = format!("/api/apps/{dev}");
    let form = json!({ "name": "Notes (dev)", "platforms": ["web"], "location_detail": "country", "shares_accounts": false });
    assert_eq!(owner.status(Method::PUT, &path, form.clone()).await, 204);
    assert_eq!(owner.get("/api/apps").await[2]["dev"], true);
    let mut marked = form;
    marked["name"] = json!("Old");
    marked["dev"] = json!(true);
    assert_eq!(owner.status(Method::PUT, &format!("/api/apps/{}", old["id"]), marked).await, 204);
    assert_eq!(of(owner.get("/api/controls").await), std::slice::from_ref(&live));
    s.stop().await;
}

/// Reports, feedback and people: the three places where test data could reach the real numbers.
#[tokio::test]
async fn test_data_of_a_development_app_stays_out_of_reports_feedback_and_people() {
    use dwell_contract::{Identify, Platform};
    use dwell_server::identity;
    let s = Server::start().await;
    let mut owner = s.owner().await;
    let id = 1_000_000 + (Uuid::new_v4().as_u128() % 1_000_000_000) as i32;
    sqlx::query(sqlx::AssertSqlSafe(format!("ALTER TABLE app ALTER id RESTART WITH {id}"))).execute(&s.pg).await.unwrap();
    owner.json(Method::POST, "/api/apps", json!({ "name": "N", "platforms": ["web"], "shares_accounts": true, "dev_app": true })).await;
    let (install, visitor) = (Uuid::new_v4(), Uuid::new_v4());
    let at = chrono::Utc::now().format("%F %T%.3f").to_string();
    let day = chrono::Utc::now().date_naive();
    let event = |app: i32, visitor: Uuid| json!({ "app": app, "name": "open", "ts": at, "corrected": at, "day": day, "event_id": Uuid::new_v4(), "install": install, "visitor": visitor, "session": visitor, "platform": "web", "version": "1", "country": "DE", "region": "", "city": "", "props": "{}" }).to_string();
    ClickHouse::from_env().insert_events([event(id, visitor), event(id + 1, Uuid::new_v4()), event(id + 1, Uuid::new_v4())].join("\n")).await.unwrap();
    for (query, people) in [("", 1.0), ("&dev=true", 2.0), (&format!("&app={}", id + 1), 2.0)] {
        assert_eq!(owner.get(&format!("/api/reports?days=7{query}")).await["all"]["sum"]["people"], people, "{query}");
    }
    for (app, text) in [(id, "live"), (id + 1, "test")] {
        sqlx::query("INSERT INTO feedback (app_id, id, install, kind, message, platform, version, country) VALUES ($1, $2, $3, 'idea', $4, 'web', '1', '')").bind(app).bind(Uuid::new_v4()).bind(install).bind(text).execute(&s.pg).await.unwrap();
    }
    for (query, text) in [("", "live"), ("?dev=true", "test")] {
        let list = owner.get(&format!("/api/feedback{query}")).await;
        assert_eq!((list.as_array().unwrap().len(), &list[0]["message"]), (1, &json!(text)), "{query}");
    }
    let mut keys = vec![];
    for app in [id, id + 1] { keys.push(identity::link(&s.pg, app, "anna", &Identify { install, visitor, platform: Platform::Web, token: String::new() }).await.unwrap().person); }
    assert_ne!(keys[0], keys[1], "the same account in a development app is somebody else");
    s.stop().await;
}
