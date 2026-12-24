//! Custom fields: the details that apps send with events ("props"). ClickHouse has the values, PostgreSQL what the team calls them.
use super::{Admin, access::{Member, Permission}, audit, error::Error, reports};
use axum::{Json, extract::{Path, Query, State}, http::StatusCode};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{collections::HashMap, sync::Arc};

const LONGEST: usize = 100;

#[derive(Deserialize)] struct Found { key: String, events: Vec<String>, people: u64, kinds: Vec<String> }

/// What the team wrote about the fields of an app: key, name, description, unit.
pub async fn described(admin: &Admin, app: i32) -> sqlx::Result<Vec<(String, String, String, String)>> {
    sqlx::query_as("SELECT key, name, about, unit FROM field WHERE app_id = $1 ORDER BY lower(name), key").bind(app).fetch_all(&admin.pg).await
}

/// The fields of an event, each with its key and what kind of value it has.
pub fn kinds() -> String {
    format!("arrayMap(kv -> (kv.1, transform(substring(kv.2, 1, 1), ['\"', 't', 'f', '{{', '['], ['text', 'switch', 'switch', 'json', 'json'], 'number')),
                    arrayFilter(kv -> kv.2 != 'null' AND lengthUTF8(kv.1) BETWEEN 1 AND {LONGEST}, JSONExtractKeysAndValuesRaw(props)))")
}

/// The fields that arrived in the last 90 days, most people first, then those that are only described.
pub async fn list(State(admin): State<Arc<Admin>>, member: Member, Path(app): Path<i32>) -> Result<Json<Value>, Error> {
    member.require_in(Permission::ReadApp, app)?;
    let (names, found) = tokio::try_join!(
        async { described(&admin, app).await.map_err(Error::from) },
        async {
            // Most events of an app have the same fields. People are counted once for each such set and then put together, not for each field of each event.
            admin.ch.rows::<Found>(&format!("SELECT field.1 AS key, arraySort(groupUniqArrayArray(100)(names)) AS events, uniqExactMerge(who) AS people, groupUniqArray(field.2) AS kinds
                FROM (SELECT fields, groupUniqArray(100)(name) AS names, uniqExactState(visitor) AS who FROM (SELECT name, visitor, {} AS fields FROM person_events WHERE app = {app} AND day > today() - 90 AND props != '{{}}' AND {}) GROUP BY fields)
                ARRAY JOIN fields AS field GROUP BY key ORDER BY people DESC, key LIMIT 200", kinds(), reports::by_people())).await.map_err(Error::from)
        },
    )?;
    let mut slots: Vec<Option<(String, String, String, String)>> = names.into_iter().map(Some).collect();
    let index: HashMap<String, usize> = slots.iter().enumerate().filter_map(|(i, n)| n.as_ref().map(|n| (n.0.clone(), i))).collect();
    let mut all: Vec<Value> = found.into_iter().map(|f| {
        let own = index.get(&f.key).and_then(|&i| slots[i].take());
        let kind = if let [one] = f.kinds.as_slice() { one } else { "mixed" };
        let described = own.is_some();
        let (_, name, about, unit) = own.unwrap_or_default();
        json!({ "key": f.key, "described": described, "name": name, "about": about, "unit": unit, "kind": kind, "events": f.events, "people": f.people })
    }).collect();
    all.extend(slots.into_iter().flatten().map(|(key, name, about, unit)| json!({ "key": key, "described": true, "name": name, "about": about, "unit": unit, "kind": null, "events": [], "people": 0 })));
    Ok(Json(json!(all)))
}

#[derive(Deserialize)]
pub struct Description { name: String, #[serde(default)] about: String, #[serde(default)] unit: String }

pub async fn describe(State(admin): State<Arc<Admin>>, member: Member, Path((app, key)): Path<(i32, String)>, Json(form): Json<Description>) -> Result<StatusCode, Error> {
    member.require_in(Permission::ChangeApp, app)?;
    let (name, about, unit) = (form.name.trim(), form.about.trim(), form.unit.trim());
    if key.trim().is_empty() || key.chars().count() > LONGEST { return Err(Error::Bad("The name for developers needs 1 to 100 characters")) }
    if name.is_empty() || name.chars().count() > 100 { return Err(Error::Bad("The field needs a name of up to 100 characters")) }
    if about.chars().count() > 300 || unit.chars().count() > 20 { return Err(Error::Bad("The description can have 300 characters and the unit 20")) }
    if [&key, name, about, unit].iter().any(|t| t.contains('\0')) { return Err(Error::Bad("This has characters that cannot be saved")) }
    let mut tx = admin.pg.begin().await?;
    let saved = sqlx::query("INSERT INTO field (app_id, key, name, about, unit) SELECT id, $2, $3, $4, $5 FROM app WHERE id = $1 ON CONFLICT (app_id, key) DO UPDATE SET name = $3, about = $4, unit = $5")
        .bind(app).bind(&key).bind(name).bind(about).bind(unit).execute(&mut *tx).await?;
    if saved.rows_affected() == 0 { return Err(Error::NotFound) }
    audit(&mut *tx, member.id, Some(app), "field.change", json!({ "key": key })).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Only the description. What apps sent is part of their events and stays.
pub async fn forget(State(admin): State<Arc<Admin>>, member: Member, Path((app, key)): Path<(i32, String)>) -> Result<StatusCode, Error> {
    member.require_in(Permission::ChangeApp, app)?;
    let mut tx = admin.pg.begin().await?;
    if sqlx::query("DELETE FROM field WHERE app_id = $1 AND key = $2").bind(app).bind(&key).execute(&mut *tx).await?.rows_affected() == 0 { return Err(Error::NotFound) }
    audit(&mut *tx, member.id, Some(app), "field.remove", json!({ "key": key })).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct Which { app: i32, key: String, event: Option<String> }
#[derive(Deserialize)] struct Sum { people: u64, times: u64, different: u64, numbers: u64, low: f64, typical: f64, average: f64, high: f64, total: f64 }
#[derive(Deserialize)] struct Part { raw: String, people: u64, times: u64 }

/// The values of one field: who sent them, how often, and what numbers come to.
pub async fn numbers(State(admin): State<Arc<Admin>>, member: Member, Query(range): Query<reports::Range>, Query(which): Query<Which>) -> Result<Json<Value>, Error> {
    member.require_in(Permission::ReadApp, which.app)?;
    if which.key.chars().count() > LONGEST || which.event.as_ref().is_some_and(|e| e.chars().count() > LONGEST) { return Err(Error::Bad("Choose a field")) }
    let (this, ch) = reports::condition(&admin, &member, &range).await?.ok_or(Error::NotFound)?;
    let (event, only) = which.event.as_deref().map_or(("", ""), |e| (e, " AND name = {event:String}"));
    // A copy of an event that is not merged yet must not count twice.
    let from = format!("(SELECT visitor, JSONExtractRaw(props, {{key:String}}) AS raw FROM person_events WHERE {this}{only} AND JSONHas(props, {{key:String}}) AND raw != 'null' LIMIT 1 BY event_id)");
    let values = [("param_key", which.key.as_str()), ("param_event", event)];
    let (sum, parts) = tokio::try_join!(
        async { ch.rows_with::<Sum>(&format!("SELECT uniqExact(visitor) AS people, count() AS times, uniqExact(raw) AS different, countIf(n IS NOT NULL) AS numbers, ifNull(min(n), 0) AS low, ifNull(quantileExact(0.5)(n), 0) AS typical, ifNull(avg(n), 0) AS average, ifNull(max(n), 0) AS high, ifNull(sum(n), 0) AS total FROM (SELECT visitor, raw, toFloat64OrNull(raw) AS n FROM {from})"), &values).await },
        async { ch.rows_with::<Part>(&format!("SELECT raw, uniqExact(visitor) AS people, count() AS times FROM {from} GROUP BY raw ORDER BY people DESC, times DESC, raw LIMIT 50"), &values).await },
    )?;
    let sum = sum.first().ok_or(Error::NotFound)?;
    // One text among the numbers would make their average a lie.
    let numbers = (sum.times > 0 && sum.numbers == sum.times).then(|| json!({ "low": sum.low, "typical": sum.typical, "average": sum.average, "high": sum.high, "total": sum.total }));
    let parts: Vec<_> = parts.into_iter().map(|p| json!({ "value": serde_json::from_str(&p.raw).unwrap_or(Value::String(p.raw)), "people": p.people, "times": p.times })).collect();
    Ok(Json(json!({ "people": sum.people, "times": sum.times, "different": sum.different, "numbers": numbers, "values": parts })))
}
