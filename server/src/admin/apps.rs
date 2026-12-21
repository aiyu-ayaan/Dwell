//! Apps and their public keys.
use super::{Admin, access::{Member, Permission}, audit, error::Error};
use crate::apps;
use axum::{Json, extract::{Path, State}, http::StatusCode, response::IntoResponse};
use dwell_contract::Platform;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{collections::BTreeSet, sync::Arc};

pub async fn list(State(admin): State<Arc<Admin>>, member: Member) -> Result<Json<Value>, Error> {
    let rows: Vec<(i32, String, String, Vec<String>, i64)> = sqlx::query_as("SELECT id, name, time_zone, ARRAY(SELECT platform FROM app_platform WHERE app_id = app.id ORDER BY 1), (SELECT count(*) FROM feedback WHERE app_id = app.id AND done_at IS NULL) FROM app ORDER BY id").fetch_all(&admin.pg).await?;
    Ok(Json(rows.into_iter().filter_map(|(id, name, zone, platforms, open)| {
        let role = member.role_in(id)?;
        Some(json!({ "id": id, "name": name, "time_zone": zone, "platforms": platforms, "role": role, "open_feedback": open }))
    }).collect()))
}

#[derive(Deserialize)]
pub struct NewApp { name: String, platforms: Vec<Platform>, time_zone: Option<String> }

pub async fn create(State(admin): State<Arc<Admin>>, member: Member, Json(form): Json<NewApp>) -> Result<impl IntoResponse, Error> {
    member.require(Permission::CreateApp)?;
    let zone = form.time_zone.as_deref().unwrap_or("UTC");
    if form.name.trim().is_empty() || form.name.chars().count() > 100 { return Err(Error::Bad("The app needs a name of up to 100 characters")) }
    if zone.parse::<chrono_tz::Tz>().is_err() { return Err(Error::Bad("Unknown time zone")) }
    let platforms: BTreeSet<_> = form.platforms.iter().map(|p| p.name().to_owned()).collect();
    if platforms.is_empty() { return Err(Error::Bad("Choose at least one platform")) }
    let (id, key) = apps::create(&admin.pg, form.name.trim(), &platforms.into_iter().collect::<Vec<_>>(), zone).await?;
    audit(&admin.pg, member.id, Some(id), "app.create", json!({})).await?;
    Ok((StatusCode::CREATED, Json(json!({ "id": id, "key": key }))))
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
