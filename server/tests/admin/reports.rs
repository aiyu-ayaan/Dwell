//! Reports counted by hand: each event set is small, and the expected numbers are worked out beside it.
//! ClickHouse is shared between tests, so each app gets a random ID.
use crate::setup::*;
use dwell_server::clickhouse::ClickHouse;
use reqwest::Method;
use serde_json::{Value, json};
use uuid::Uuid;

/// An app with web, desktop and Android.
async fn app(s: &Server, owner: &mut Browser) -> i32 {
    let id = 1_000_000 + (Uuid::new_v4().as_u128() % 1_000_000_000) as i32;
    sqlx::query(sqlx::AssertSqlSafe(format!("ALTER TABLE app ALTER id RESTART WITH {id}"))).execute(&s.pg).await.unwrap();
    owner.json(Method::POST, "/api/apps", json!({ "name": "A", "platforms": ["web", "desktop", "android"] })).await;
    id
}

/// Events of an app at noon `ago` days before today, so that the numbers do not change with the time of the day. Each person has one visit on each day and platform.
struct Events { app: i32, now: chrono::DateTime<chrono::Utc>, rows: Vec<String> }
impl Events {
    #[allow(clippy::too_many_arguments)] // one line for each event reads like a table
    fn add(&mut self, who: Uuid, ago: i64, second: i64, platform: &str, version: &str, name: &str, props: Value) {
        let day = (self.now - chrono::TimeDelta::days(ago)).date_naive();
        let at = (day.and_hms_opt(12, 0, 0).unwrap() + chrono::TimeDelta::seconds(second)).format("%F %T%.3f").to_string();
        let visit = Uuid::from_u128(who.as_u128() ^ ((ago as u128) << 8) ^ u128::from(platform.as_bytes()[0]));
        self.rows.push(json!({ "app": self.app, "name": name, "ts": at, "corrected": at, "day": day, "event_id": Uuid::new_v4(), "install": who, "visitor": who, "session": visit,
            "platform": platform, "version": version, "country": "", "region": "", "city": "", "props": props.to_string() }).to_string());
    }
    async fn send(&mut self) { ClickHouse::from_env().insert_events(std::mem::take(&mut self.rows).join("\n")).await.unwrap() }
}

/// The definitions of 03-features-and-design.md and both kinds of retention, for 30 days: the days 29 to 0 ago, compared with 59 to 30 ago.
#[tokio::test]
async fn every_definition_by_hand() {
    let s = Server::start().await;
    let mut owner = s.owner().await;
    let id = app(&s, &mut owner).await;
    let mut e = Events { app: id, now: chrono::Utc::now(), rows: vec![] };
    let [mia, noa, ola, pia, rob] = [(); 5].map(|()| Uuid::new_v4());
    // Who, days ago, where, version, and how many seconds that visit is long.
    for (who, ago, platform, version, seconds) in [
        (mia, 40, "web", "1", 0), (mia, 39, "desktop", "7", 0), (mia, 33, "desktop", "7", 0), (mia, 10, "web", "2", 10), // back after 30 days, on the web too
        (noa, 20, "web", "1", 20), (noa, 19, "desktop", "7", 30), (noa, 13, "web", "2", 40),                             // new. Back after 1 day on desktop, after 7 days on the web
        (ola, 35, "desktop", "7", 0), (ola, 5, "web", "1", 50),                                                         // back after 30 days, but on the web
        (pia, 45, "web", "1", 0),                                                                                       // did not come back
        (rob, 80, "web", "1", 0), (rob, 2, "web", "1", 210)] {                                                           // away for longer than the 30 days before
        for second in [0, seconds] { e.add(who, ago, second, platform, version, "open", json!({})); }
    }
    e.send().await;

    let o = owner.get(&format!("/api/reports?days=30&app={id}")).await;
    let sum = &o["all"]["sum"];
    // People: Mia, Noa, Ola and Rob now, and Mia, Ola and Pia before. New: Noa now, and Mia, Ola and Pia before. Each day somebody was there is a visit.
    assert_eq!((&sum["people"], &sum["fresh"], &sum["visits"]), (&json!(4.0), &json!(1.0), &json!(6.0)));
    assert_eq!((&sum["before"]["people"], &sum["before"]["fresh"], &sum["before"]["visits"]), (&json!(3.0), &json!(3.0), &json!(5.0)));
    // Six days of a person: 10, 20, 30, 40, 50 and 210 seconds. Together 360, so 60 on average. The upper middle one is 40, and 9 of 10 stay up to 210.
    assert_eq!((&sum["average_time"], &sum["time"], &sum["most_time"]), (&json!(60.0), &json!(40.0), &json!(210.0)));
    // The day after the start in these 30 days: only Noa's, and she was there, but on another platform. The 7th day: Noa's, on the same one, and Ola's,
    // who was not there: 1 of 2.
    // The 30th day: Mia's and Ola's, who were there, and Pia's, who was not: 2 of 3. Only Mia was on the platform she started on: 1 of 3.
    assert_eq!((&sum["back"], &sum["back_same"]), (&json!([100.0, 50.0, 67.0]), &json!([0.0, 50.0, 33.0])));
    // Four on the web and Noa on desktop too: more than the 4 people. Mia, Noa, Pia and Rob started on the web, Ola on desktop. The 30th day of the web group: Mia yes, Pia no.
    let on: Vec<_> = o["platforms"].as_array().unwrap().iter().map(|p| json!([p["platform"], p["sum"]["people"], p["sum"]["back"], p["sum"]["back_same"]])).collect();
    assert_eq!(json!(on), json!([["web", 4.0, [100.0, 100.0, 50.0], [0.0, 100.0, 50.0]], ["desktop", 1.0, [null, 0.0, 100.0], [null, 0.0, 0.0]]]));
    // With one platform chosen there is only that platform, so both kinds are the same: Noa came back to the web on the 7th day, not on the 1st.
    // Ola's first day on the web is 5 days ago, so she is new there. Her next day is over, and she was not there: still 0 of 2.
    let web = owner.get(&format!("/api/reports?days=30&app={id}&platform=web")).await["all"]["sum"].clone();
    assert_eq!((&web["people"], &web["fresh"], &web["back"], &web["back_same"]), (&json!(4.0), &json!(2.0), &json!([0.0, 100.0, 50.0]), &json!([0.0, 100.0, 50.0])));

    let u = owner.get(&format!("/api/reports/usage?days=30&app={id}")).await;
    // New: Noa. Here before and now: Mia and Ola. Back after a break: Rob. Gone quiet: Pia.
    assert_eq!(u["life"], json!({ "fresh": 1, "known": 2, "back": 1, "quiet": 1 }));
    // Six days of a person in 30 days. Of the 4 people, 0.2 are there on a normal day: 5 of 100.
    assert_eq!((&u["normal_day"], &u["people"]), (&json!(0.2), &json!(4)));
    // The last version on each platform in these days: web 2 for Mia and Noa, web 1 for Ola and Rob, desktop 7 for Noa.
    assert_eq!(u["versions"], json!([{ "app": id, "platform": "web", "version": "1", "people": 2 }, { "app": id, "platform": "web", "version": "2", "people": 2 }, { "app": id, "platform": "desktop", "version": "7", "people": 1 }]));
    // Mia, Noa, Ola and Pia started in the last 8 weeks, Rob did not.
    assert_eq!(u["weeks"].as_array().unwrap().iter().map(|w| w["people"].as_u64().unwrap()).sum::<u64>(), 4);
    assert_eq!(owner.status(Method::DELETE, &format!("/api/apps/{id}"), json!({ "confirm": "A" })).await, 204);
    s.stop().await;
}

/// Only people who ever sent a value, with everything they did.
#[tokio::test]
async fn a_value_of_a_custom_field_chooses_the_same_people_in_every_report() {
    let s = Server::start().await;
    let mut owner = s.owner().await;
    let id = app(&s, &mut owner).await;
    let mut e = Events { app: id, now: chrono::Utc::now(), rows: vec![] };
    let [anna, phone, ben, cleo, dan, person] = [(); 6].map(|()| Uuid::new_v4());
    let odd = "a\\b\n\t\"' OR 1=1 --";
    // Anna sent pdf 3 days ago. She is signed in on her phone too, which never sent it.
    e.add(anna, 9, 0, "web", "1", "open", json!({}));
    e.add(anna, 3, 0, "web", "1", "export", json!({ "format": "pdf", "pages": 1.0, "photos": true }));
    e.add(anna, 3, 60, "web", "1", "open", json!({}));
    e.add(anna, 2, 0, "web", "1", "open", json!({}));
    e.add(phone, 1, 0, "android", "5", "open", json!({}));
    // Cleo sent it long before these days, and belongs to the same group. Ben and Dan sent something else.
    e.add(cleo, 20, 0, "web", "1", "export", json!({ "format": "pdf" }));
    e.add(cleo, 2, 0, "web", "2", "open", json!({}));
    e.add(ben, 3, 0, "android", "5", "export", json!({ "format": "docx", "pages": "1" }));
    e.add(dan, 1, 0, "web", "2", "open", json!({ "format": "PDF", "note": odd, "photos": false }));
    e.send().await;
    let ch = ClickHouse::from_env();
    ch.insert_links([anna, phone].map(|v| json!({ "app": id, "visitor": v, "person": person }).to_string()).join("\n")).await.unwrap();

    let ask = |path: &str, key: &str, is: Value| { let q = reqwest::Url::parse_with_params("http://x", [("days", "7"), ("app", &id.to_string()), ("sent", key), ("is", &is.to_string())]).unwrap(); format!("/api{path}{}{}", if path.contains('?') { "&" } else { "?" }, q.query().unwrap()) };
    let pdf = |path: &str| ask(path, "format", json!("pdf"));
    // Anna and Cleo. Anna has 3 visits in these days and Cleo 1. In the days before there was only Anna. Nobody is new.
    let o = owner.get(&pdf("/reports")).await;
    let sum = &o["all"]["sum"];
    assert_eq!((&sum["people"], &sum["signed_in"], &sum["fresh"], &sum["visits"], &sum["before"]["people"], &sum["most_time"]), (&json!(2.0), &json!(1.0), &json!(0.0), &json!(4.0), &json!(1.0), &json!(60.0)));
    // Anna started 9 days ago and was there after 7 days.
    assert_eq!(sum["back"], json!([null, 100.0, null]));
    assert_eq!(o["platforms"].as_array().unwrap().iter().map(|p| p["sum"]["people"].as_f64().unwrap()).collect::<Vec<_>>(), [2.0, 1.0], "her phone belongs to her");
    assert_eq!(owner.get(&pdf("/reports?platform=android")).await["all"]["sum"]["people"], 1.0, "the group stays the same on another platform");
    let u = owner.get(&pdf("/reports/usage")).await;
    assert_eq!((&u["people"], &u["life"]), (&json!(2), &json!({ "fresh": 0, "known": 1, "back": 1, "quiet": 0 })));
    assert_eq!(u["actions"].as_array().unwrap().iter().map(|a| json!([a["name"], a["people"], a["times"], a["people_before"], a["platforms"]])).collect::<Vec<_>>(), [json!(["open", 2, 4, 1, ["web", "android"]]), json!(["export", 1, 1, 0, ["web"]])]);
    assert_eq!(u["versions"].as_array().unwrap().iter().map(|v| v["people"].as_u64().unwrap()).sum::<u64>(), 3, "Anna on two platforms and Cleo");
    let export = owner.get(&pdf("/reports/event?name=export")).await;
    assert_eq!((&export["everyone"], &export["all"]["people"], &export["all"]["times"]), (&json!(2), &json!(1), &json!(1)));
    assert_eq!(owner.get(&pdf("/reports/field?key=format")).await["values"], json!([{ "value": "pdf", "people": 1, "times": 1 }]));
    assert_eq!(owner.get(&pdf("/reports/funnel?hours=1&steps=%5B%22export%22,%22open%22%5D")).await, json!([1, 1]));
    assert_eq!(owner.get(&pdf("/reports/devices")).await["platforms"], json!([{ "path": ["web"], "people": 1 }, { "path": ["web", "android"], "people": 1 }]));
    assert_eq!(owner.get(&pdf("/reports/places")).await, json!({ "places": [], "small": 0, "unknown": 2 }));
    assert_eq!(owner.get(&pdf("/people")).await.as_array().unwrap().len(), 2);

    // The type counts, but not how it is written. A text is never SQL.
    for (key, is, people) in [("pages", json!(1), 1.0), ("pages", json!("1"), 1.0), ("photos", json!(true), 1.0), ("photos", json!("true"), 0.0), ("note", json!(odd), 1.0), ("format", json!("x') OR 1=1 --"), 0.0), ("x') OR 1=1 --", json!("pdf"), 0.0), ("nothing", json!(""), 0.0)] {
        assert_eq!(owner.get(&ask("/reports", key, is.clone())).await["all"]["sum"]["people"], people, "{key} {is}");
    }
    for bad in [format!("app={id}&sent=format"), format!("app={id}&is=1"), format!("app={id}&sent=format&is=pdf"), format!("app={id}&sent=format&is=%5B1%5D"), "sent=format&is=1".into()] { assert_eq!(owner.status(Method::GET, &format!("/api/reports?{bad}"), Value::Null).await, 400, "{bad}"); }
    assert_eq!(owner.status(Method::DELETE, &format!("/api/apps/{id}"), json!({ "confirm": "A" })).await, 204);
    s.stop().await;
}

#[tokio::test]
async fn new_names_are_missing_only_once_the_list_is_started() {
    let s = Server::start().await;
    let mut owner = s.owner().await;
    let id = app(&s, &mut owner).await;
    let path = format!("/api/apps/{id}/events");
    let mut e = Events { app: id, now: chrono::Utc::now(), rows: vec![] };
    let who = Uuid::new_v4();
    e.add(who, 1, 0, "web", "1", "app_opened", json!({}));
    e.add(who, 1, 1, "web", "1", "export", json!({ "pages": 3, "format": "pdf", "nothing": null }));
    e.add(who, 1, 1, "android", "1", "export", json!({ "pages": "3", "format": "pdf", "nothing": 1 }));
    e.add(who, 1, 2, "android", "1", "open", json!({ "pages": true }));
    e.add(who, 20, 2, "web", "1", "old_name", json!({}));
    e.add(who, 1, 3, "web", "1", "app_active", json!({}));
    e.send().await;
    let missing = |list: &Value| { let mut names: Vec<_> = list["events"].as_array().unwrap().iter().filter(|e| e["missing"] == true).map(|e| e["name"].as_str().unwrap().to_owned()).collect(); names.sort(); names };
    let before = owner.get(&path).await;
    assert_eq!((&before["started"], missing(&before), before["events"].as_array().unwrap().len(), &before["differ"]), (&json!(false), vec![], 4, &json!([])), "an app that already sends events has no warnings");

    // A name of its own does not start the list.
    assert_eq!(owner.status(Method::PUT, &format!("{path}/export"), json!({ "title": " Saved as a file ", "about": "Any format" })).await, 204);
    assert_eq!(owner.get("/api/apps").await[0]["event_names"], json!({ "export": "Saved as a file" }));
    assert_eq!(owner.get(&path).await["started"], false);
    // Nothing gets in that was not named: "open" was not seen yet. Old names are not warned about, and neither is the library's own.
    assert_eq!(owner.status(Method::POST, &path, json!({ "names": ["export", "planned"] })).await, 204);
    let list = owner.get(&path).await;
    assert_eq!(missing(&list), ["open"]);
    let one = |list: &Value, name: &str| list["events"].as_array().unwrap().iter().find(|e| e["name"] == name).unwrap().clone();
    assert_eq!((&one(&list, "export")["title"], &one(&list, "export")["platforms"], &one(&list, "planned")["last"]), (&json!("Saved as a file"), &json!(["web", "android"]), &Value::Null), "starting keeps what was written");
    // "pages" is a number on the web and a text on Android. That "open" sends it too, as yes or no, is another event. null is no type.
    assert_eq!(list["differ"], json!([{ "event": "export", "key": "pages", "sent": [{ "platform": "web", "kinds": ["number"] }, { "platform": "android", "kinds": ["text"] }] }]));

    assert_eq!(owner.status(Method::PUT, &format!("{path}/open"), json!({})).await, 204);
    assert_eq!(missing(&owner.get(&path).await), Vec::<String>::new());
    assert_eq!(owner.status(Method::DELETE, &format!("{path}/open"), Value::Null).await, 204);
    assert_eq!(missing(&owner.get(&path).await), ["open"]);
    for bad in [json!({ "title": "a".repeat(101) }), json!({ "about": "a".repeat(301) }), json!({ "title": "a\0" })] { assert_eq!(owner.status(Method::PUT, &format!("{path}/open"), bad.clone()).await, 400, "{bad}"); }
    assert_eq!(owner.status(Method::DELETE, &path, Value::Null).await, 204);
    let stopped = owner.get(&path).await;
    assert_eq!((missing(&stopped), &stopped["differ"], &one(&stopped, "export")["title"]), (vec![], &json!([]), &json!("Saved as a file")));
    assert_eq!(owner.status(Method::DELETE, &format!("/api/apps/{id}"), json!({ "confirm": "A" })).await, 204);
    s.stop().await;
}
