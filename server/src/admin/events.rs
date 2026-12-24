//! The names of events of an app: one list for all platforms. Dwell takes in everything, and only says what is not on the list.
use super::{Admin, access::{Member, Permission}, audit, error::Error, fields, reports};
use axum::{Json, extract::{Path, State}, http::StatusCode};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{collections::HashMap, sync::Arc};

/// Older ones are not warned about: a mistake that was corrected leaves by itself.
const RECENT: u8 = 7;
/// A name that the library sends by itself. Nobody has to put it on a list.
const LIBRARY: &str = "app_opened";
const MOST: usize = 1000;

#[derive(Deserialize)] struct Arrived { name: String, platforms: Vec<String>, last: String, recent: u8 }
#[derive(Deserialize)] struct Differs { event: String, key: String, sent: Vec<(String, Vec<String>)> }

/// The names of the last 90 days and those on the list. Once the list is started: which new names are missing in it, and which fields come in several types.
pub async fn list(State(admin): State<Arc<Admin>>, member: Member, Path(app): Path<i32>) -> Result<Json<Value>, Error> {
    member.require_in(Permission::ReadApp, app)?;
    let started: bool = sqlx::query_scalar("SELECT events_listed_at IS NOT NULL FROM app WHERE id = $1").bind(app).fetch_optional(&admin.pg).await?.ok_or(Error::NotFound)?;
    let (listed, arrived, differ) = tokio::try_join!(
        async { sqlx::query_as::<_, (String, String, String)>("SELECT name, title, about FROM event WHERE app_id = $1 ORDER BY name").bind(app).fetch_all(&admin.pg).await.map_err(Error::from) },
        async { admin.ch.rows::<Arrived>(&format!("SELECT name, arraySort(p -> indexOf(['web', 'desktop', 'android'], p), groupUniqArray(platform)) AS platforms, toString(max(day)) AS last, max(day) > today() - {RECENT} AS recent
            FROM events WHERE app = {app} AND day > today() - 90 AND {} GROUP BY name ORDER BY max(day) DESC, count() DESC, name LIMIT {MOST}", reports::by_people())).await.map_err(Error::from) },
        // The same field of the same event. Two events may use one name for different things.
        async { if !started { return Ok(vec![]) } admin.ch.rows::<Differs>(&format!("SELECT name AS event, key, arraySort(p -> indexOf(['web', 'desktop', 'android'], p.1), groupArray((platform, kinds))) AS sent
            FROM (SELECT name, platform, field.1 AS key, arraySort(groupUniqArray(field.2)) AS kinds FROM (SELECT DISTINCT name, platform, {} AS fields FROM events WHERE app = {app} AND day > today() - {RECENT} AND props != '{{}}' AND {})
                ARRAY JOIN fields AS field GROUP BY name, platform, key) GROUP BY name, key HAVING length(groupUniqArrayArray(kinds)) > 1 ORDER BY event, key LIMIT 100", fields::kinds(), reports::by_people())).await.map_err(Error::from) },
    )?;
    let mut listed: HashMap<_, _> = listed.into_iter().map(|(name, title, about)| (name, (title, about))).collect();
    let mut all: Vec<Value> = arrived.into_iter().map(|a| {
        let own = listed.remove(&a.name);
        let missing = started && own.is_none() && a.recent == 1 && a.name != LIBRARY;
        let on_list = own.is_some();
        let (title, about) = own.unwrap_or_default();
        json!({ "name": a.name, "listed": on_list, "title": title, "about": about, "platforms": a.platforms, "last": a.last, "missing": missing })
    }).collect();
    let mut waiting: Vec<_> = listed.into_iter().collect();
    waiting.sort();
    all.extend(waiting.into_iter().map(|(name, (title, about))| json!({ "name": name, "listed": true, "title": title, "about": about, "platforms": [], "last": null, "missing": false })));
    let differ: Vec<_> = differ.into_iter().map(|d| json!({ "event": d.event, "key": d.key, "sent": d.sent.into_iter().map(|(platform, kinds)| json!({ "platform": platform, "kinds": kinds })).collect::<Vec<_>>() })).collect();
    Ok(Json(json!({ "started": started, "events": all, "differ": differ })))
}

fn check(name: &str) -> Result<(), Error> {
    if name.is_empty() || name.chars().count() > 100 || name.contains('\0') { Err(Error::Bad("The name for developers needs 1 to 100 characters")) } else { Ok(()) }
}

#[derive(Deserialize)]
pub struct Names { names: Vec<String> }

/// Puts names on the list as they are, and starts it. The names come from the page, so nothing gets in that nobody has seen.
pub async fn add(State(admin): State<Arc<Admin>>, member: Member, Path(app): Path<i32>, Json(form): Json<Names>) -> Result<StatusCode, Error> {
    member.require_in(Permission::ChangeApp, app)?;
    if form.names.len() > MOST { return Err(Error::Bad("Add at most 1,000 names at once")) }
    let names: Vec<&String> = form.names.iter().filter(|n| check(n).is_ok()).collect();
    let mut tx = admin.pg.begin().await?;
    if sqlx::query("UPDATE app SET events_listed_at = coalesce(events_listed_at, now()) WHERE id = $1").bind(app).execute(&mut *tx).await?.rows_affected() == 0 { return Err(Error::NotFound) }
    sqlx::query("INSERT INTO event (app_id, name) SELECT $1, unnest($2::text[]) ON CONFLICT DO NOTHING").bind(app).bind(&names).execute(&mut *tx).await?;
    audit(&mut *tx, member.id, Some(app), "event.list", json!({ "names": names.len() })).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// No more warnings. The names and descriptions stay.
pub async fn stop(State(admin): State<Arc<Admin>>, member: Member, Path(app): Path<i32>) -> Result<StatusCode, Error> {
    member.require_in(Permission::ChangeApp, app)?;
    let mut tx = admin.pg.begin().await?;
    if sqlx::query("UPDATE app SET events_listed_at = NULL WHERE id = $1 AND events_listed_at IS NOT NULL").bind(app).execute(&mut *tx).await?.rows_affected() == 0 { return Err(Error::NotFound) }
    audit(&mut *tx, member.id, Some(app), "event.stop", json!({})).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct Description { #[serde(default)] title: String, #[serde(default)] about: String }

/// Puts one name on the list, or changes what the team calls it. An empty title shows the name for developers.
pub async fn describe(State(admin): State<Arc<Admin>>, member: Member, Path((app, name)): Path<(i32, String)>, Json(form): Json<Description>) -> Result<StatusCode, Error> {
    member.require_in(Permission::ChangeApp, app)?;
    let (title, about) = (form.title.trim(), form.about.trim());
    check(&name)?;
    if title.chars().count() > 100 || about.chars().count() > 300 { return Err(Error::Bad("The name can have 100 characters and the description 300")) }
    if [title, about].iter().any(|t| t.contains('\0')) { return Err(Error::Bad("This has characters that cannot be saved")) }
    let mut tx = admin.pg.begin().await?;
    let saved = sqlx::query("INSERT INTO event (app_id, name, title, about) SELECT id, $2, $3, $4 FROM app WHERE id = $1 ON CONFLICT (app_id, name) DO UPDATE SET title = $3, about = $4")
        .bind(app).bind(&name).bind(title).bind(about).execute(&mut *tx).await?;
    if saved.rows_affected() == 0 { return Err(Error::NotFound) }
    audit(&mut *tx, member.id, Some(app), "event.change", json!({ "name": name })).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Only from the list. What arrived stays, and new ones are taken in as before.
pub async fn forget(State(admin): State<Arc<Admin>>, member: Member, Path((app, name)): Path<(i32, String)>) -> Result<StatusCode, Error> {
    member.require_in(Permission::ChangeApp, app)?;
    let mut tx = admin.pg.begin().await?;
    if sqlx::query("DELETE FROM event WHERE app_id = $1 AND name = $2").bind(app).bind(&name).execute(&mut *tx).await?.rows_affected() == 0 { return Err(Error::NotFound) }
    audit(&mut *tx, member.id, Some(app), "event.remove", json!({ "name": name })).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
