//! Controls of an app: reading, changing, history. Undo in the app saves an older setting again.
use super::{Admin, access::{Member, Permission}, audit, error::Error, reports::SMALL};
use dwell_contract::Platform;
use crate::controls::{Kind, Rule, Setting};
use axum::{Json, extract::{Path, State}, http::StatusCode, response::IntoResponse};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::types::Json as Column;
use std::sync::Arc;

type Row = (i32, String, Kind, String, Value, Column<Vec<Rule>>, bool, i32, String, String);

/// Of every app the person may see.
pub async fn list(State(admin): State<Arc<Admin>>, member: Member) -> Result<Json<Value>, Error> {
    let rows: Vec<Row> = if member.role.is_some() {
        sqlx::query_as("SELECT app_id, key, kind, name, value, rules, off, version, about, unit FROM control ORDER BY lower(name), app_id").fetch_all(&admin.pg).await?
    } else if member.apps.is_empty() {
        vec![]
    } else {
        let apps: Vec<i32> = member.apps.keys().copied().collect();
        sqlx::query_as("SELECT app_id, key, kind, name, value, rules, off, version, about, unit FROM control WHERE app_id = ANY($1) ORDER BY lower(name), app_id")
            .bind(&apps).fetch_all(&admin.pg).await?
    };
    Ok(Json(rows.into_iter()
        .map(|(app, key, kind, name, value, rules, off, version, about, unit)| json!({ "about": about, "unit": unit, "app": app, "key": key, "kind": kind, "version": version, "name": name, "value": value, "rules": rules, "off": off })).collect()))
}

async fn platforms(admin: &Admin, app: i32) -> Result<Vec<String>, Error> {
    let platforms: Vec<String> = sqlx::query_scalar("SELECT platform FROM app_platform WHERE app_id = $1").bind(app).fetch_all(&admin.pg).await?;
    if platforms.is_empty() { Err(Error::NotFound) } else { Ok(platforms) }
}

pub async fn remember(db: &mut sqlx::PgConnection, app: i32, key: &str, member: i32, setting: &Setting) -> sqlx::Result<()> {
    sqlx::query("INSERT INTO control_change (app_id, key, member_id, setting) VALUES ($1, $2, $3, $4)").bind(app).bind(key).bind(member).bind(Column(setting)).execute(db).await.map(drop)
}

#[derive(Deserialize)]
pub struct New { key: String, kind: Kind, #[serde(flatten)] setting: Setting }

pub async fn create(State(admin): State<Arc<Admin>>, member: Member, Path(app): Path<i32>, Json(form): Json<New>) -> Result<impl IntoResponse, Error> {
    member.require_in(Permission::ChangeApp, app)?;
    let ok = form.key.len() <= 60 && form.key.starts_with(|c: char| c.is_ascii_lowercase()) && form.key.bytes().all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'_'));
    if !ok { return Err(Error::Bad("The name for developers starts with a letter and has only a to z, 0 to 9 and _")) }
    form.setting.check(form.kind, &platforms(&admin, app).await?).map_err(Error::Bad)?;
    let (s, mut tx) = (&form.setting, admin.pg.begin().await?);
    let made = sqlx::query("INSERT INTO control (app_id, key, kind, name, value, rules, off, about, unit) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9) ON CONFLICT DO NOTHING")
        .bind(app).bind(&form.key).bind(form.kind).bind(&s.name).bind(&s.value).bind(Column(&s.rules)).bind(s.off).bind(&s.about).bind(&s.unit).execute(&mut *tx).await?;
    if made.rows_affected() == 0 { return Err(Error::Conflict("This app already has a control with this name for developers")) }
    remember(&mut tx, app, &form.key, member.id, s).await?;
    audit(&mut *tx, member.id, Some(app), "control.create", json!({ "key": form.key })).await?;
    tx.commit().await?;
    Ok(StatusCode::CREATED)
}

#[derive(Deserialize)]
pub struct Change { version: i32, #[serde(flatten)] setting: Setting }

/// `version` is the one the person saw. If somebody else was faster, nothing is overwritten.
pub async fn change(State(admin): State<Arc<Admin>>, member: Member, Path((app, key)): Path<(i32, String)>, Json(form): Json<Change>) -> Result<StatusCode, Error> {
    member.require_in(Permission::ChangeApp, app)?;
    let kind: Kind = sqlx::query_scalar("SELECT kind FROM control WHERE app_id = $1 AND key = $2").bind(app).bind(&key).fetch_optional(&admin.pg).await?.ok_or(Error::NotFound)?;
    form.setting.check(kind, &platforms(&admin, app).await?).map_err(Error::Bad)?;
    let (s, mut tx) = (&form.setting, admin.pg.begin().await?);
    let changed = sqlx::query("UPDATE control SET name = $4, value = $5, rules = $6, off = $7, about = $8, unit = $9, version = version + 1 WHERE app_id = $1 AND key = $2 AND version = $3")
        .bind(app).bind(&key).bind(form.version).bind(&s.name).bind(&s.value).bind(Column(&s.rules)).bind(s.off).bind(&s.about).bind(&s.unit).execute(&mut *tx).await?;
    if changed.rows_affected() == 0 { return Err(Error::Conflict("Somebody else changed this control. Reload the page to see it")) }
    remember(&mut tx, app, &key, member.id, s).await?;
    audit(&mut *tx, member.id, Some(app), "control.change", json!({ "key": key })).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Apps then use the value that is built into them.
pub async fn remove(State(admin): State<Arc<Admin>>, member: Member, Path((app, key)): Path<(i32, String)>) -> Result<StatusCode, Error> {
    member.require_in(Permission::ChangeApp, app)?;
    let mut tx = admin.pg.begin().await?;
    if sqlx::query("DELETE FROM control WHERE app_id = $1 AND key = $2").bind(app).bind(&key).execute(&mut *tx).await?.rows_affected() == 0 { return Err(Error::NotFound) }
    audit(&mut *tx, member.id, Some(app), "control.remove", json!({ "key": key })).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)] struct Group { platform: String, version: String, country: String, place: u8, people: u64 }

/// How many devices of the last 30 days would get which value from this setting. Nothing is saved.
pub async fn preview(State(admin): State<Arc<Admin>>, member: Member, Path((app, key)): Path<(i32, String)>, Json(setting): Json<Setting>) -> Result<Json<Value>, Error> {
    member.require_in(Permission::ReadApp, app)?;
    let kind: Kind = sqlx::query_scalar("SELECT kind FROM control WHERE app_id = $1 AND key = $2").bind(app).bind(&key).fetch_optional(&admin.pg).await?.ok_or(Error::NotFound)?;
    setting.check(kind, &platforms(&admin, app).await?).map_err(Error::Bad)?;
    // The same order as place_in() in controls.rs, a test compares them.
    let groups: Vec<Group> = admin.ch.rows_with(&format!("SELECT p AS platform, version, country, toUInt8(reinterpretAsUInt32(reverse(substring(SHA256(concat(unhex(replaceAll(toString(install), '-', '')), {{key:String}})), 1, 4))) % 100) AS place, count() AS people
        FROM (SELECT install, argMax(platform, corrected) AS p, argMax(version, corrected) AS version, argMax(country, corrected) AS country FROM events WHERE app = {app} AND day > today() - 30 GROUP BY install) GROUP BY p, version, country, place"), &[("param_key", &key)]).await?;
    let mut sums: Vec<(String, Value, u64)> = vec![];
    for g in groups {
        let platform = match g.platform.as_str() { "web" => Platform::Web, "desktop" => Platform::Desktop, _ => Platform::Android };
        let value = setting.value_at(platform, &g.version, &g.country, g.place);
        match sums.iter_mut().find(|s| s.0 == g.platform && s.1 == value) { Some(s) => s.2 += g.people, None => sums.push((g.platform, value, g.people)) }
    }
    sums.sort_by_key(|s| std::cmp::Reverse(s.2));
    // A line about a country would otherwise tell how many people a small place has.
    let named = setting.rules.iter().any(|r| !r.countries.is_empty());
    Ok(Json(sums.into_iter().map(|(platform, value, people)| json!({ "platform": platform, "value": value, "people": (!named || people >= SMALL).then_some(people) })).collect()))
}

pub async fn history(State(admin): State<Arc<Admin>>, member: Member, Path((app, key)): Path<(i32, String)>) -> Result<Json<Value>, Error> {
    member.require_in(Permission::ReadApp, app)?;
    let rows: Vec<(i64, chrono::DateTime<chrono::Utc>, Option<String>, Value)> = sqlx::query_as(
        "SELECT c.id, c.at, m.name, c.setting FROM control_change c LEFT JOIN team_member m ON m.id = c.member_id WHERE c.app_id = $1 AND c.key = $2 ORDER BY c.id DESC LIMIT 50").bind(app).bind(key).fetch_all(&admin.pg).await?;
    Ok(Json(rows.into_iter().map(|(id, at, by, setting)| json!({ "id": id, "at": at.to_rfc3339(), "by": by, "setting": setting })).collect()))
}
