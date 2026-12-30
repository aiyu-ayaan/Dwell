//! Single people: a list, one page for each, export and deletion. Who looks at a person is written down.
//! Somebody who signed in has all their devices on one page. Everybody else is one visitor on one device.
use super::{Admin, access::{Member, Permission}, apps::Typed, audit, error::Error, fields, reports};
use crate::{controls::{self, Who}, deletion};
use axum::{Json, extract::{Path, Query, State}, http::StatusCode};
use dwell_contract::Platform;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::HashMap, sync::Arc};
use uuid::Uuid;

#[derive(Serialize, Deserialize)] struct Known { app: i32, visitor: Uuid, #[serde(default)] user: Option<String>, platforms: Vec<String>, version: String, country: String, days: u64, visits: u64, last: i64 }

#[derive(Deserialize)]
pub struct Search { #[serde(default)] q: String }

/// The 200 who were here last. A search looks at the start of the number, and of the company's own ID.
pub async fn list(State(admin): State<Arc<Admin>>, member: Member, Query(range): Query<reports::Range>, Query(search): Query<Search>) -> Result<Json<Value>, Error> {
    let q = search.q.trim().to_lowercase();
    let Some((this, ch)) = reports::condition(&admin, &member, &range).await? else { return Ok(Json(json!([]))) };
    let mut only = String::new();
    if !q.is_empty() {
        if q.chars().count() > 200 || q.contains('\0') { return Ok(Json(json!([]))) }
        let found: Vec<Uuid> = sqlx::query_scalar("SELECT DISTINCT key FROM person WHERE starts_with(lower(user_id), $1) LIMIT 200").bind(&q).fetch_all(&admin.pg).await?;
        // Only what looks like a number may stand in the SQL.
        let number = q.len() <= 36 && q.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-');
        let ways: Vec<String> = [number.then(|| format!("startsWith(toString(visitor), '{q}')")), (!found.is_empty()).then(|| format!("visitor IN ({})", quoted(&found)))].into_iter().flatten().collect();
        if ways.is_empty() { return Ok(Json(json!([]))) }
        only = format!(" AND ({})", ways.join(" OR "));
    }
    let mut people: Vec<Known> = ch.rows(&format!("SELECT app, visitor, arraySort(p -> indexOf(['web', 'desktop', 'android'], p), groupUniqArray(platform)) AS platforms, max(l).2 AS version, max(l).3 AS country, uniqExact(day) AS days, uniqExact(session) AS visits, toUnixTimestamp64Milli(max(l).1) AS last
        FROM (SELECT app, visitor, platform, day, session, last AS l FROM person_visits WHERE {this}{only}) GROUP BY app, visitor ORDER BY last DESC, visitor LIMIT 200")).await?;
    if !people.is_empty() {
        let keys: Vec<Uuid> = people.iter().map(|p| p.visitor).collect();
        let users: HashMap<(i32, Uuid), String> = sqlx::query_as::<_, (i32, Uuid, String)>("SELECT app_id, key, user_id FROM person WHERE key = ANY($1)")
            .bind(&keys).fetch_all(&admin.pg).await?
            .into_iter().map(|(app, key, user)| ((app, key), user)).collect();
        for p in &mut people { p.user = users.get(&(p.app, p.visitor)).cloned() }
    }
    Ok(Json(json!(people)))
}

/// IDs only, never text.
fn quoted(ids: &[Uuid]) -> String { ids.iter().map(|i| format!("'{i}'")).collect::<Vec<_>>().join(",") }

/// Who is behind a number: the person and all their visitors, also when the number is one of these visitors.
pub struct Someone { person: Option<i64>, key: Option<Uuid>, user: Option<String>, visitors: Vec<Uuid>, /** Known from sign-ins only. */ installs: Vec<Uuid> }
type Row = (i64, Uuid, String, Vec<Uuid>, Vec<Uuid>);
const PERSON: &str = "SELECT p.id, p.key, p.user_id, array_remove(array_agg(v.id), NULL), array_remove(array_agg(DISTINCT v.install_id), NULL) FROM person p LEFT JOIN visitor v ON v.app_id = p.app_id AND v.person_id = p.id WHERE p.app_id = $1 AND";
fn someone((person, key, user, visitors, installs): Row) -> Someone { Someone { person: Some(person), key: Some(key), user: Some(user), visitors, installs } }

async fn find(admin: &Admin, app: i32, id: Uuid) -> sqlx::Result<Someone> {
    let found: Option<Row> = sqlx::query_as(sqlx::AssertSqlSafe(format!("{PERSON} (p.key = $2 OR p.id = (SELECT person_id FROM visitor WHERE app_id = $1 AND id = $2)) GROUP BY p.id"))).bind(app).bind(id).fetch_optional(&admin.pg).await?;
    Ok(found.map_or_else(|| Someone { person: None, key: Some(id), user: None, visitors: vec![id], installs: vec![] }, someone))
}
/// By the company's own ID, exactly.
pub async fn by_user(admin: &Admin, app: i32, user: &str) -> sqlx::Result<Option<Someone>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!("{PERSON} p.user_id = $2 GROUP BY p.id"))).bind(app).bind(user).fetch_optional(&admin.pg).await?.map(someone))
}
impl Someone {
    fn events(&self, app: i32) -> String { format!("app = {app} AND visitor IN ({})", quoted(&self.visitors)) }
    pub fn unknown(user: &str) -> Self { Self { person: None, key: None, user: Some(user.into()), visitors: vec![], installs: vec![] } }
}

#[derive(Deserialize)] struct Span { first: i64, last: i64 }
#[derive(Serialize, Deserialize)] struct Day { day: chrono::NaiveDate, platform: String, minutes: f64 }
#[derive(Serialize, Deserialize)] struct Event { id: Uuid, name: String, at: i64, day: chrono::NaiveDate, platform: String, version: String, props: String }
#[derive(Serialize, Deserialize)] struct Device { install: Uuid, platform: String, version: String, country: String, region: String, city: String, first: i64, last: i64 }

async fn devices(admin: &Admin, who: &str) -> anyhow::Result<Vec<Device>> {
    admin.ch.rows(&format!("SELECT install, p AS platform, argMax(v, t) AS version, argMax(c, t) AS country, argMax(r, t) AS region, argMax(i, t) AS city, toUnixTimestamp64Milli(min(t)) AS first, toUnixTimestamp64Milli(max(t)) AS last
        FROM (SELECT install, platform AS p, version AS v, country AS c, region AS r, city AS i, corrected AS t FROM events WHERE {who}) GROUP BY install, p ORDER BY last DESC")).await
}

type Said = (Uuid, String, Option<i16>, String, String, String, chrono::DateTime<chrono::Utc>, String, String, String, String);
async fn feedback(admin: &Admin, app: i32, installs: &[Uuid], limit: Option<i64>) -> sqlx::Result<Vec<Value>> {
    let rows: Vec<Said> = sqlx::query_as("SELECT id, kind, score, message, platform, version, received_at, system, system_version, device, language FROM feedback WHERE app_id = $1 AND install = ANY($2) ORDER BY received_at DESC LIMIT $3").bind(app).bind(installs).bind(limit).fetch_all(&admin.pg).await?;
    Ok(rows.into_iter().map(|(id, kind, score, message, platform, version, at, system, system_version, device, language)| json!({ "id": id, "kind": kind, "score": score, "message": message, "platform": platform, "version": version, "at": at.to_rfc3339(), "system": system, "system_version": system_version, "device": device, "language": language })).collect())
}
/// Without what somebody else said on the same device.
async fn consent(admin: &Admin, app: i32, installs: &[Uuid], person: Option<i64>, limit: Option<i64>) -> sqlx::Result<Vec<Value>> {
    let rows: Vec<(Uuid, String, String, bool, chrono::DateTime<chrono::Utc>)> = sqlx::query_as("SELECT install_id, platform, purpose, agreed, changed_at FROM consent c JOIN install i ON i.app_id = c.app_id AND i.id = c.install_id WHERE c.app_id = $1 AND install_id = ANY($2) AND (person_id IS NULL OR person_id = $4) ORDER BY changed_at DESC LIMIT $3").bind(app).bind(installs).bind(limit).bind(person).fetch_all(&admin.pg).await?;
    Ok(rows.into_iter().map(|(install, platform, purpose, agreed, at)| json!({ "install": install, "platform": platform, "purpose": purpose, "agreed": agreed, "at": at.to_rfc3339() })).collect())
}

pub async fn show(State(admin): State<Arc<Admin>>, member: Member, Path((app, visitor)): Path<(i32, Uuid)>, Query(range): Query<reports::Range>) -> Result<Json<Value>, Error> {
    member.require_in(Permission::ReadApp, app)?;
    let someone = find(&admin, app, visitor).await?;
    let who = someone.events(app);
    let (first, today) = reports::days(&admin, app, &range).await?;
    let these = format!("{who} AND day BETWEEN '{first}' AND '{today}'");
    let ch = &admin.ch;
    let of_person = format!("app = {app} AND visitor = '{}' AND day BETWEEN '{first}' AND '{today}'", someone.key.unwrap_or(visitor));
    let (span, days, events, devices) = tokio::try_join!(
        async { ch.rows::<Span>(&format!("SELECT toUnixTimestamp64Milli(min(corrected)) AS first, toUnixTimestamp64Milli(max(corrected)) AS last FROM events WHERE {who} HAVING count() > 0")).await },
        async { ch.rows::<Day>(&format!("SELECT day, {}, ms / 60000 AS minutes FROM {} ORDER BY day", reports::PART, reports::time(&of_person, false))).await },
        async { ch.rows::<Event>(&format!("SELECT event_id AS id, name, toUnixTimestamp64Milli(corrected) AS at, day, platform, version, props FROM events WHERE {these} AND {} ORDER BY corrected DESC LIMIT 1 BY event_id LIMIT 500", reports::by_people())).await },
        devices(&admin, &who),
    )?;
    let Some(span) = span.first() else { return Err(Error::NotFound) };
    let installs: Vec<Uuid> = devices.iter().map(|d| d.install).collect();
    let (controls, described, _, said, agreed) = tokio::try_join!(
        async { if devices.is_empty() { Ok(vec![]) } else { controls::read(&admin.pg, Some(&[app]), false).await } },
        fields::described(&admin, app),
        audit(&admin.pg, member.id, Some(app), "person.view", json!({})),
        feedback(&admin, app, &installs, Some(200)),
        consent(&admin, app, &installs, someone.person, Some(200)),
    )?;
    let gets: Vec<_> = devices.first().map(|d| {
        let platform = match d.platform.as_str() { "web" => Platform::Web, "desktop" => Platform::Desktop, _ => Platform::Android };
        let who = Who::seen(platform, &d.version, &d.country);
        controls.into_iter().map(|c| { let value = c.setting.value_for(&c.key, &who, d.install); json!({ "key": c.key, "name": c.setting.name, "built_in": value.is_none(), "value": value }) }).collect()
    }).unwrap_or_default();
    let names: Vec<_> = described.into_iter().map(|(key, name, _, unit)| json!({ "key": key, "name": name, "unit": unit })).collect();
    // Platform "" is the whole day: two devices at the same time count once.
    let (whole, days): (Vec<_>, Vec<_>) = days.into_iter().partition(|d| d.platform.is_empty());
    Ok(Json(json!({ "user": someone.user, "minutes": whole.iter().map(|d| d.minutes).sum::<f64>(), "first": span.first, "last": span.last, "from": first, "to": today, "days": days, "events": events, "fields": names, "controls": gets,
        "feedback": said, "consent": agreed, "devices": devices })))
}

pub async fn export(State(admin): State<Arc<Admin>>, member: Member, Path((app, visitor)): Path<(i32, Uuid)>) -> Result<Json<Value>, Error> {
    member.require_in(Permission::ChangeApp, app)?;
    let someone = find(&admin, app, visitor).await?;
    Ok(Json(everything(&admin, app, &someone, Some(member.id)).await?))
}

/// Without a member it was the company's backend. A member who left is empty in the log too.
fn said_by(by: Option<i32>) -> Value { if by.is_some() { json!({}) } else { json!({ "by": "server" }) } }

/// Everything Dwell has about this person, as JSON. `by` is empty for the company's backend.
pub async fn everything(admin: &Admin, app: i32, someone: &Someone, by: Option<i32>) -> Result<Value, Error> {
    let who = someone.events(app);
    let events: Vec<Value> = admin.ch.rows(&format!("SELECT event_id, visitor, name, ts, corrected, day, install, session, platform, version, country, region, city, props FROM events WHERE {who} ORDER BY corrected LIMIT 1 BY event_id")).await?;
    if events.is_empty() && someone.person.is_none() { return Err(Error::NotFound) }
    let devices = devices(admin, &who).await?;
    let installs: Vec<Uuid> = devices.iter().map(|d| d.install).chain(someone.installs.iter().copied()).collect();
    let (_, said, agreed, refused) = tokio::try_join!(
        audit(&admin.pg, by, Some(app), "person.export", said_by(by)),
        feedback(admin, app, &installs, None),
        consent(admin, app, &installs, someone.person, None),
        sqlx::query_as::<_, (String, chrono::DateTime<chrono::Utc>)>("SELECT purpose, refused_at FROM refusal WHERE app_id = $1 AND person_id = $2").bind(app).bind(someone.person).fetch_all(&admin.pg),
    )?;
    Ok(json!({ "visitor": someone.key, "user": someone.user, "events": events, "devices": devices, "feedback": said, "consent": agreed,
        "refused_everywhere": refused.into_iter().map(|(purpose, at)| json!({ "purpose": purpose, "at": at.to_rfc3339() })).collect::<Vec<_>>() }))
}

/// Events, feedback and consent of the devices. If the app is used on them again, it begins from nothing.
pub async fn remove(State(admin): State<Arc<Admin>>, member: Member, Path((app, visitor)): Path<(i32, Uuid)>, Json(form): Json<Typed>) -> Result<StatusCode, Error> {
    member.require_in(Permission::ChangeApp, app)?;
    if form.confirm != visitor.to_string()[..8] { return Err(Error::Bad("The number you typed is not the one of this person")) }
    let mut someone = find(&admin, app, visitor).await?;
    if someone.person.is_none() {
        // Only the events say which device it was.
        someone.installs = deletion::installs(&admin.ch, app, &someone.visitors).await?;
        if someone.installs.is_empty() { return Err(Error::NotFound) }
    }
    erase(&admin, app, someone, Some(member.id)).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// PostgreSQL deletes at once and remembers the rest, see deletion.rs. So it is done even when ClickHouse is down now.
pub async fn erase(admin: &Admin, app: i32, someone: Someone, by: Option<i32>) -> Result<(), Error> {
    let mut tx = admin.pg.begin().await?;
    let visitors = deletion::erase(&mut tx, app, someone.person, someone.visitors, someone.installs).await?;
    let id = deletion::record(&mut tx, app, someone.user.map(|u| deletion::mark_user(&admin.key, app, &u)), &visitors).await?;
    audit(&mut *tx, by, Some(app), "person.remove", said_by(by)).await?;
    tx.commit().await?;
    deletion::hide_now(&admin.pg, &admin.ch, id).await;
    Ok(())
}
