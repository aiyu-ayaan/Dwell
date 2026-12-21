//! Single people: a list, one page for each, export and deletion. Who looks at a person is written down.
//! Until apps can tell Dwell who signed in, a person is one visitor on one device.
use super::{Admin, access::{Member, Permission}, apps::{Typed, forget}, audit, error::Error, fields, reports};
use crate::controls::{self, Who};
use axum::{Json, extract::{Path, Query, State}, http::StatusCode};
use dwell_contract::Platform;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::sync::Arc;
use uuid::Uuid;

#[derive(Serialize, Deserialize)] struct Known { app: i32, visitor: Uuid, platform: String, version: String, country: String, days: u64, visits: u64, last: i64 }

#[derive(Deserialize)]
pub struct Search { #[serde(default)] q: String }

/// The 200 who were here last.
pub async fn list(State(admin): State<Arc<Admin>>, member: Member, Query(range): Query<reports::Range>, Query(search): Query<Search>) -> Result<Json<Value>, Error> {
    let q = search.q.trim().to_lowercase();
    if q.len() > 36 || !q.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-') { return Ok(Json(json!([]))) }
    let Some(this) = reports::condition(&admin, &member, &range).await? else { return Ok(Json(json!([]))) };
    Ok(Json(json!(admin.ch.rows::<Known>(&format!("SELECT app, visitor, argMax(platform, corrected) AS platform, argMax(version, corrected) AS version, argMax(country, corrected) AS country, uniqExact(day) AS days, uniqExact(session) AS visits, toUnixTimestamp64Milli(max(corrected)) AS last
        FROM (SELECT app, visitor, platform AS platform, version AS version, country AS country, day, session, corrected FROM events WHERE {this} AND startsWith(toString(visitor), '{q}')) GROUP BY app, visitor ORDER BY last DESC, visitor LIMIT 200")).await?)))
}

#[derive(Deserialize)] struct Span { first: i64, last: i64 }
#[derive(Serialize, Deserialize)] struct Day { day: chrono::NaiveDate, platform: String, minutes: f64 }
#[derive(Serialize, Deserialize)] struct Event { id: Uuid, name: String, at: i64, day: chrono::NaiveDate, platform: String, version: String, props: String }
#[derive(Serialize, Deserialize)] struct Device { install: Uuid, platform: String, version: String, country: String, region: String, city: String, first: i64, last: i64 }

async fn devices(admin: &Admin, who: &str) -> anyhow::Result<Vec<Device>> {
    admin.ch.rows(&format!("SELECT install, p AS platform, argMax(v, t) AS version, argMax(c, t) AS country, argMax(r, t) AS region, argMax(i, t) AS city, toUnixTimestamp64Milli(min(t)) AS first, toUnixTimestamp64Milli(max(t)) AS last
        FROM (SELECT install, platform AS p, version AS v, country AS c, region AS r, city AS i, corrected AS t FROM events WHERE {who}) GROUP BY install, p ORDER BY last DESC")).await
}

type Said = (Uuid, String, Option<i16>, String, String, String, chrono::DateTime<chrono::Utc>);
async fn feedback(admin: &Admin, app: i32, installs: &[Uuid]) -> sqlx::Result<Vec<Value>> {
    let rows: Vec<Said> = sqlx::query_as("SELECT id, kind, score, message, platform, version, received_at FROM feedback WHERE app_id = $1 AND install = ANY($2) ORDER BY received_at DESC").bind(app).bind(installs).fetch_all(&admin.pg).await?;
    Ok(rows.into_iter().map(|(id, kind, score, message, platform, version, at)| json!({ "id": id, "kind": kind, "score": score, "message": message, "platform": platform, "version": version, "at": at.to_rfc3339() })).collect())
}
async fn consent(admin: &Admin, app: i32, installs: &[Uuid]) -> sqlx::Result<Vec<Value>> {
    let rows: Vec<(String, bool, chrono::DateTime<chrono::Utc>)> = sqlx::query_as("SELECT purpose, agreed, changed_at FROM consent WHERE app_id = $1 AND install_id = ANY($2) ORDER BY changed_at DESC").bind(app).bind(installs).fetch_all(&admin.pg).await?;
    Ok(rows.into_iter().map(|(purpose, agreed, at)| json!({ "purpose": purpose, "agreed": agreed, "at": at.to_rfc3339() })).collect())
}

pub async fn show(State(admin): State<Arc<Admin>>, member: Member, Path((app, visitor)): Path<(i32, Uuid)>, Query(range): Query<reports::Range>) -> Result<Json<Value>, Error> {
    member.require_in(Permission::ReadApp, app)?;
    let who = format!("app = {app} AND visitor = '{visitor}'");
    let (first, today) = reports::days(&admin, app, &range).await?;
    let these = format!("{who} AND day BETWEEN '{first}' AND '{today}'");
    let ch = &admin.ch;
    let (span, days, events, devices) = tokio::try_join!(
        async { ch.rows::<Span>(&format!("SELECT toUnixTimestamp64Milli(min(corrected)) AS first, toUnixTimestamp64Milli(max(corrected)) AS last FROM events WHERE {who} HAVING count() > 0")).await },
        async { ch.rows::<Day>(&format!("SELECT day, platform, seconds / 60 AS minutes FROM {} ORDER BY day", reports::time(&these))).await },
        async { ch.rows::<Event>(&format!("SELECT event_id AS id, name, toUnixTimestamp64Milli(corrected) AS at, day, platform, version, props FROM events WHERE {these} ORDER BY corrected DESC LIMIT 1 BY event_id LIMIT 500")).await },
        devices(&admin, &who),
    )?;
    let Some(span) = span.first() else { return Err(Error::NotFound) };
    let installs: Vec<Uuid> = devices.iter().map(|d| d.install).collect();
    let mut gets = vec![];
    if let Some(d) = devices.first() {
        let platform = match d.platform.as_str() { "web" => Platform::Web, "desktop" => Platform::Desktop, _ => Platform::Android };
        let who = Who { platform, version: &d.version, country: &d.country, install: d.install };
        for c in controls::load(&admin.pg).await?.remove(&app).into_iter().flatten() { gets.push(json!({ "key": c.key, "name": c.setting.name, "value": c.value_for(&who) })) }
    }
    let names: Vec<_> = fields::described(&admin, app).await?.into_iter().map(|(key, name, _, unit)| json!({ "key": key, "name": name, "unit": unit })).collect();
    audit(&admin.pg, member.id, Some(app), "person.view", json!({})).await?;
    Ok(Json(json!({ "first": span.first, "last": span.last, "from": first, "to": today, "days": days, "events": events, "fields": names, "controls": gets,
        "feedback": feedback(&admin, app, &installs).await?, "consent": consent(&admin, app, &installs).await?, "devices": devices })))
}

/// Everything Dwell has about this person, as JSON.
pub async fn export(State(admin): State<Arc<Admin>>, member: Member, Path((app, visitor)): Path<(i32, Uuid)>) -> Result<Json<Value>, Error> {
    member.require_in(Permission::ChangeApp, app)?;
    let who = format!("app = {app} AND visitor = '{visitor}'");
    let events: Vec<Value> = admin.ch.rows(&format!("SELECT event_id, name, ts, corrected, day, install, session, platform, version, country, region, city, props FROM events WHERE {who} ORDER BY corrected LIMIT 1 BY event_id")).await?;
    if events.is_empty() { return Err(Error::NotFound) }
    let devices = devices(&admin, &who).await?;
    let installs: Vec<Uuid> = devices.iter().map(|d| d.install).collect();
    audit(&admin.pg, member.id, Some(app), "person.export", json!({})).await?;
    Ok(Json(json!({ "visitor": visitor, "events": events, "devices": devices, "feedback": feedback(&admin, app, &installs).await?, "consent": consent(&admin, app, &installs).await? })))
}

/// Events, feedback and consent of the devices. If the app is used on them again, it begins from nothing.
pub async fn remove(State(admin): State<Arc<Admin>>, member: Member, Path((app, visitor)): Path<(i32, Uuid)>, Json(form): Json<Typed>) -> Result<StatusCode, Error> {
    member.require_in(Permission::ChangeApp, app)?;
    if form.confirm != visitor.to_string()[..8] { return Err(Error::Bad("The number you typed is not the one of this person")) }
    let who = format!("app = {app} AND visitor = '{visitor}'");
    let installs: Vec<Uuid> = devices(&admin, &who).await?.iter().map(|d| d.install).collect();
    if installs.is_empty() { return Err(Error::NotFound) }
    // What stands in PostgreSQL first: the events say which devices it belongs to, so a second try must still find them.
    let mut tx = admin.pg.begin().await?;
    sqlx::query("DELETE FROM feedback WHERE app_id = $1 AND install = ANY($2)").bind(app).bind(&installs).execute(&mut *tx).await?;
    sqlx::query("DELETE FROM install WHERE app_id = $1 AND id = ANY($2)").bind(app).bind(&installs).execute(&mut *tx).await?;
    audit(&mut *tx, member.id, Some(app), "person.remove", json!({})).await?;
    tx.commit().await?;
    forget(&admin, who).await?;
    Ok(StatusCode::NO_CONTENT)
}
