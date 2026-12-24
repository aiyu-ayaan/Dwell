//! Apps and their public keys.
use super::{Admin, access::{Member, Permission}, audit, error::Error};
use crate::{apps, identity, controls::{self, Control}};
use axum::{Json, extract::{Path, State}, http::StatusCode, response::IntoResponse};
use dwell_contract::Platform;
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::types::Json as Column;
use std::{collections::BTreeSet, sync::Arc};

#[derive(Deserialize)] struct Used { app: i32, platform: String, people: u64 }

pub async fn list(State(admin): State<Arc<Admin>>, member: Member) -> Result<Json<Value>, Error> {
    let rows: Vec<(i32, String, String, Vec<String>, i64, Option<String>, String, bool, bool, Option<String>, Column<Value>)> = sqlx::query_as("SELECT id, name, time_zone, ARRAY(SELECT platform FROM app_platform WHERE app_id = app.id ORDER BY array_position(ARRAY['web', 'desktop', 'android'], platform)),
        (SELECT count(*) FROM feedback WHERE app_id = app.id AND done_at IS NULL), icon, location_detail, shares_accounts, sign_in_key IS NOT NULL, (SELECT kind FROM app_login WHERE app_id = app.id),
        (SELECT coalesce(jsonb_object_agg(name, title), '{}') FROM event WHERE app_id = app.id AND title <> '') FROM app ORDER BY id").fetch_all(&admin.pg).await?;
    // The menu is on every page and has to work without ClickHouse. Then `people` is missing.
    let used = admin.ch.rows::<Used>("SELECT app, platform, uniqExactIf(visitor, day > today() - 30) AS people FROM person_activity GROUP BY GROUPING SETS ((app), (app, platform))").await.inspect_err(|e| eprintln!("admin: {e}")).ok();
    Ok(Json(rows.into_iter().filter_map(|(id, name, zone, platforms, open, icon, location, shares, key, login, Column(events))| {
        let role = member.role_in(id)?;
        let people = used.as_ref().map(|u| u.iter().find(|u| u.app == id && u.platform.is_empty()).map_or(0, |u| u.people));
        let connected: Vec<_> = used.iter().flatten().filter(|u| u.app == id && !u.platform.is_empty()).map(|u| &u.platform).collect();
        Some(json!({ "id": id, "name": name, "time_zone": zone, "platforms": platforms, "role": role, "open_feedback": open, "icon": icon, "location_detail": location, "shares_accounts": shares, "signs_in": key || login.is_some(), "sign_in_key": key, "login": login, "event_names": events, "people": people, "connected": connected }))
    }).collect()))
}

/// A link is loaded by the browsers of the team. A picture is stored here, made small by the page that sends it.
fn check_icon(icon: &Option<String>) -> Result<(), Error> {
    let Some(icon) = icon else { return Ok(()) };
    let picture = ["png", "jpeg", "webp"].iter().find_map(|t| icon.strip_prefix(&format!("data:image/{t};base64,")));
    let ok = match picture {
        Some(data) => icon.len() <= 100_000 && !data.is_empty() && data.bytes().all(|b| b.is_ascii_alphanumeric() || b"+/=".contains(&b)),
        None => icon.len() <= 2000 && reqwest::Url::parse(icon).is_ok_and(|u| u.scheme() == "https" && u.username().is_empty() && u.password().is_none()),
    };
    if ok { Ok(()) } else { Err(Error::Bad("The icon has to be a small PNG, JPEG or WebP picture, or a link that begins with https://")) }
}

fn check_name(name: &str) -> Result<(), Error> {
    if name.trim().is_empty() || name.chars().count() > 100 { Err(Error::Bad("The app needs a name of up to 100 characters")) } else { Ok(()) }
}

fn names(platforms: &[Platform]) -> Result<Vec<String>, Error> {
    let names: BTreeSet<_> = platforms.iter().map(|p| p.name().to_owned()).collect();
    if names.is_empty() { Err(Error::Bad("Choose at least one platform")) } else { Ok(names.into_iter().collect()) }
}

#[derive(Deserialize)]
pub struct NewApp { name: String, platforms: Vec<Platform>, time_zone: Option<String>, icon: Option<String>, #[serde(default)] shares_accounts: bool, copy_controls_from: Option<i32> }

pub async fn create(State(admin): State<Arc<Admin>>, member: Member, Json(form): Json<NewApp>) -> Result<impl IntoResponse, Error> {
    member.require(Permission::CreateApp)?;
    let zone = form.time_zone.as_deref().unwrap_or("UTC");
    check_name(&form.name)?;
    check_icon(&form.icon)?;
    if zone.parse::<chrono_tz::Tz>().is_err() { return Err(Error::Bad("Unknown time zone")) }
    let platforms = names(&form.platforms)?;
    let (id, key) = apps::create(&admin.pg, form.name.trim(), &platforms, zone).await?;
    let mut tx = admin.pg.begin().await?;
    sqlx::query("UPDATE app SET icon = $2, shares_accounts = $3 WHERE id = $1").bind(id).bind(&form.icon).bind(form.shares_accounts).execute(&mut *tx).await?;
    if let Some(from) = form.copy_controls_from {
        for Control { key, kind, mut setting, .. } in controls::read(&mut *tx, Some(&[from]), false).await? {
            // Lines for devices that the new app does not have are left out.
            setting.rules.retain_mut(|r| { let all = r.platforms.is_empty(); r.platforms.retain(|p| platforms.iter().any(|q| q == p.name())); all || !r.platforms.is_empty() });
            // A line with a version may have been for one device only, and now it would be for several.
            if setting.check(kind, &platforms).is_err() { continue }
            controls::insert(&mut tx, id, &key, kind, &setting).await?;
            super::controls::remember(&mut tx, id, &key, member.id, &setting).await?;
        }
    }
    audit(&mut *tx, member.id, Some(id), "app.create", json!({})).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(json!({ "id": id, "key": key }))))
}

#[derive(Deserialize)]
pub struct Edit { name: String, platforms: Vec<Platform>, icon: Option<String>, location_detail: String, shares_accounts: bool }

/// The time zone stays, because it decided the day of every stored event.
pub async fn change(State(admin): State<Arc<Admin>>, member: Member, Path(app): Path<i32>, Json(form): Json<Edit>) -> Result<StatusCode, Error> {
    member.require_in(Permission::ChangeApp, app)?;
    check_name(&form.name)?;
    check_icon(&form.icon)?;
    let platforms = names(&form.platforms)?;
    if !["off", "country", "region", "city"].contains(&form.location_detail.as_str()) { return Err(Error::Bad("Choose how exact a place may be")) }
    let mut tx = admin.pg.begin().await?;
    let before: Vec<String> = sqlx::query_scalar("SELECT platform FROM app_platform WHERE app_id = $1").bind(app).fetch_all(&mut *tx).await?;
    if before.is_empty() { return Err(Error::NotFound) }
    if !before.iter().all(|p| platforms.contains(p)) { return Err(Error::Bad("Web, desktop and Android can be added, but not taken away. Their numbers would lose their place")) }
    sqlx::query("UPDATE app SET name = $2, icon = $3, location_detail = $4, shares_accounts = $5 WHERE id = $1").bind(app).bind(form.name.trim()).bind(&form.icon).bind(&form.location_detail).bind(form.shares_accounts).execute(&mut *tx).await?;
    sqlx::query("INSERT INTO app_platform (app_id, platform) SELECT $1, unnest($2::text[]) ON CONFLICT DO NOTHING").bind(app).bind(&platforms).execute(&mut *tx).await?;
    if let [only] = &before[..] && platforms.len() > 1 {
        // So far a line about versions could only mean this platform. From now on it has to say so.
        for Control { key, mut setting, .. } in controls::read(&mut *tx, Some(&[app]), false).await? {
            let mut changed = false;
            for r in setting.rules.iter_mut().filter(|r| r.platforms.is_empty() && (r.from.is_some() || r.below.is_some())) { r.platforms = form.platforms.iter().copied().filter(|p| p.name() == only).collect(); changed = true }
            if !changed { continue }
            sqlx::query("UPDATE control SET rules = $3, version = version + 1 WHERE app_id = $1 AND key = $2").bind(app).bind(&key).bind(Column(&setting.rules)).execute(&mut *tx).await?;
            super::controls::remember(&mut tx, app, &key, member.id, &setting).await?;
        }
    }
    audit(&mut *tx, member.id, Some(app), "app.change", json!({})).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)] struct Size { events: u64, people: u64 }

/// What would be lost, for the question before deleting.
pub async fn size(State(admin): State<Arc<Admin>>, member: Member, Path(app): Path<i32>) -> Result<Json<Value>, Error> {
    member.require(Permission::CreateApp)?;
    let (feedback, controls, keys): (i64, i64, i64) = sqlx::query_as("SELECT (SELECT count(*) FROM feedback WHERE app_id = app.id), (SELECT count(*) FROM control WHERE app_id = app.id AND removed_at IS NULL), (SELECT count(*) FROM app_key WHERE app_id = app.id AND revoked_at IS NULL) FROM app WHERE id = $1").bind(app).fetch_optional(&admin.pg).await?.ok_or(Error::NotFound)?;
    let s = admin.ch.rows::<Size>(&format!("SELECT uniqExact(event_id) AS events, uniqExact(visitor) AS people FROM person_events WHERE app = {app}")).await?.pop();
    Ok(Json(json!({ "events": s.as_ref().map_or(0, |s| s.events), "people": s.map_or(0, |s| s.people), "feedback": feedback, "controls": controls, "keys": keys })))
}

/// The name of an app, or the ID of a person. A wrong click or a script for another app stops here.
#[derive(Deserialize)]
pub struct Typed { pub confirm: String }

pub async fn remove(State(admin): State<Arc<Admin>>, member: Member, Path(app): Path<i32>, Json(form): Json<Typed>) -> Result<StatusCode, Error> {
    member.require(Permission::CreateApp)?;
    let name: String = sqlx::query_scalar("SELECT name FROM app WHERE id = $1").bind(app).fetch_optional(&admin.pg).await?.ok_or(Error::NotFound)?;
    if form.confirm != name { return Err(Error::Bad("The name you typed is not the name of this app")) }
    // The events first: if ClickHouse is down, the app stays and somebody can try again.
    forget(&admin, format!("app = {app}")).await?;
    let mut tx = admin.pg.begin().await?;
    audit(&mut *tx, member.id, None, "app.remove", json!({ "app": app })).await?;
    sqlx::query("DELETE FROM app WHERE id = $1").bind(app).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Deletes events now, and once more when those that were still on their way have arrived. `which` holds only numbers and IDs.
/// shortcut: the second time is lost if this service stops within the minute, use the deletion table when consent is built
pub async fn forget(admin: &Admin, which: String) -> anyhow::Result<()> {
    async fn delete(ch: &crate::clickhouse::ClickHouse, which: &str) -> anyhow::Result<()> {
        for table in ["events", "activity", "visits", "links"] { ch.query(&format!("DELETE FROM {table} WHERE {which}")).await?; }
        ch.forget_answers().await?; // it may still show who was deleted
        Ok(())
    }
    delete(&admin.ch, &which).await?;
    let ch = admin.ch.clone();
    tokio::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_secs(60)).await;
        if let Err(e) = delete(&ch, &which).await { eprintln!("admin: late events were not deleted: {e}") }
    });
    Ok(())
}

pub async fn keys(State(admin): State<Arc<Admin>>, member: Member, Path(app): Path<i32>) -> Result<Json<Value>, Error> {
    member.require_in(Permission::ReadApp, app)?;
    let rows: Vec<(String, chrono::DateTime<chrono::Utc>)> = sqlx::query_as("SELECT key, created_at FROM app_key WHERE app_id = $1 AND revoked_at IS NULL ORDER BY created_at").bind(app).fetch_all(&admin.pg).await?;
    Ok(Json(rows.into_iter().map(|(key, at)| json!({ "key": key, "created_at": at.to_rfc3339() })).collect()))
}

pub async fn add_key(State(admin): State<Arc<Admin>>, member: Member, Path(app): Path<i32>) -> Result<impl IntoResponse, Error> {
    member.require_in(Permission::ChangeApp, app)?;
    let key = apps::add_key(&admin.pg, app).await?.ok_or(Error::NotFound)?;
    audit(&admin.pg, member.id, Some(app), "key.create", json!({})).await?;
    Ok((StatusCode::CREATED, Json(json!({ "key": key }))))
}

/// Installed apps with this key keep their events and try once a day.
pub async fn revoke_key(State(admin): State<Arc<Admin>>, member: Member, Path((app, key)): Path<(i32, String)>) -> Result<StatusCode, Error> {
    member.require_in(Permission::ChangeApp, app)?;
    if sqlx::query("UPDATE app_key SET revoked_at = now() WHERE key = $1 AND app_id = $2 AND revoked_at IS NULL").bind(key).bind(app).execute(&admin.pg).await?.rows_affected() == 0 { return Err(Error::NotFound) }
    audit(&admin.pg, member.id, Some(app), "key.revoke", json!({})).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Signs the tokens that say who signed in. It is shown once, and the one before stops working.
pub async fn new_sign_in_key(State(admin): State<Arc<Admin>>, member: Member, Path(app): Path<i32>) -> Result<impl IntoResponse, Error> {
    member.require_in(Permission::ChangeApp, app)?;
    let mut tx = admin.pg.begin().await?;
    let key = identity::new_key(&mut *tx, &admin.key, app).await?.ok_or(Error::NotFound)?;
    audit(&mut *tx, member.id, Some(app), "sign-in-key.create", json!({})).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(json!({ "key": key }))))
}

/// People who are already linked stay linked.
pub async fn remove_sign_in_key(State(admin): State<Arc<Admin>>, member: Member, Path(app): Path<i32>) -> Result<StatusCode, Error> {
    member.require_in(Permission::ChangeApp, app)?;
    let mut tx = admin.pg.begin().await?;
    if sqlx::query("UPDATE app SET sign_in_key = NULL WHERE id = $1 AND sign_in_key IS NOT NULL").bind(app).execute(&mut *tx).await?.rows_affected() == 0 { return Err(Error::NotFound) }
    audit(&mut *tx, member.id, Some(app), "sign-in-key.remove", json!({})).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
