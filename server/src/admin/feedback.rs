//! Reading and answering for what people wrote.
use super::{Admin, access::{Member, Permission}, audit, error::Error};
use axum::{Json, extract::{Path, Query, State}, http::StatusCode};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;
use uuid::Uuid;

#[derive(Deserialize)]
pub struct Filter { app: Option<i32>, #[serde(default)] done: bool, #[serde(default)] dev: bool }

type Row = (i32, Uuid, String, Option<i16>, String, String, String, String, chrono::DateTime<chrono::Utc>, String, String, String, String);

/// The chosen app, or all that the person may see: either the development apps or the others.
async fn readable(admin: &Admin, member: &Member, filter: &Filter) -> Result<Vec<i32>, Error> {
    if let Some(app) = filter.app { member.require_in(Permission::ReadApp, app)? }
    let all: Vec<i32> = sqlx::query_scalar("SELECT id FROM app WHERE $1::int IS NOT NULL OR dev = $2").bind(filter.app).bind(filter.dev).fetch_all(&admin.pg).await?;
    Ok(all.into_iter().filter(|a| filter.app.is_none_or(|f| f == *a) && member.role_in(*a).is_some()).collect())
}

pub async fn list(State(admin): State<Arc<Admin>>, member: Member, Query(filter): Query<Filter>) -> Result<Json<Value>, Error> {
    // Asked for by app, so that hidden apps do not use up the limit.
    let apps = readable(&admin, &member, &filter).await?;
    // shortcut: only the newest 200, add pages when a team has more
    let rows: Vec<Row> = sqlx::query_as("SELECT app_id, id, kind, score, message, platform, version, country, received_at, system, system_version, device, language FROM feedback WHERE app_id = ANY($1) AND (done_at IS NOT NULL) = $2 ORDER BY received_at DESC LIMIT 200")
        .bind(apps).bind(filter.done).fetch_all(&admin.pg).await?;
    Ok(Json(rows.into_iter().map(|(app, id, kind, score, message, platform, version, country, at, system, system_version, device, language)| json!({
        "app": app, "id": id, "kind": kind, "score": score, "message": message, "platform": platform, "version": version, "country": country, "at": at.to_rfc3339(),
        "system": system, "system_version": system_version, "device": device, "language": language })).collect()))
}

/// Ratings for each app, platform and score. The newest rating of each device counts, so nobody counts twice. Marking one as done changes nothing.
pub async fn ratings(State(admin): State<Arc<Admin>>, member: Member, Query(filter): Query<Filter>) -> Result<Json<Value>, Error> {
    let apps = readable(&admin, &member, &filter).await?;
    let rows: Vec<(i32, String, i16, i64, i64)> = sqlx::query_as("SELECT app_id, platform, score, count(*), count(*) FILTER (WHERE received_at > now() - interval '30 days') FROM (SELECT DISTINCT ON (app_id, install) app_id, platform, score, received_at FROM feedback WHERE app_id = ANY($1) AND kind = 'rating' AND score IS NOT NULL ORDER BY app_id, install, received_at DESC, id) newest GROUP BY app_id, platform, score ORDER BY app_id, platform, score")
        .bind(apps).fetch_all(&admin.pg).await?;
    Ok(Json(rows.into_iter().map(|(app, platform, score, count, recent)| json!({ "app": app, "platform": platform, "score": score, "count": count, "recent": recent })).collect()))
}

#[derive(Deserialize)]
pub struct Done { done: bool }

pub async fn mark(State(admin): State<Arc<Admin>>, member: Member, Path((app, id)): Path<(i32, Uuid)>, Json(form): Json<Done>) -> Result<StatusCode, Error> {
    member.require_in(Permission::ChangeApp, app)?;
    let n = sqlx::query("UPDATE feedback SET done_at = CASE WHEN $3 THEN now() END WHERE app_id = $1 AND id = $2").bind(app).bind(id).bind(form.done).execute(&admin.pg).await?.rows_affected();
    if n == 0 { Err(Error::NotFound) } else { Ok(StatusCode::NO_CONTENT) }
}

pub async fn remove(State(admin): State<Arc<Admin>>, member: Member, Path((app, id)): Path<(i32, Uuid)>) -> Result<StatusCode, Error> {
    member.require_in(Permission::ChangeApp, app)?;
    let mut tx = admin.pg.begin().await?;
    if sqlx::query("DELETE FROM feedback WHERE app_id = $1 AND id = $2").bind(app).bind(id).execute(&mut *tx).await?.rows_affected() == 0 { return Err(Error::NotFound) }
    audit(&mut *tx, member.id, Some(app), "feedback.remove", json!({})).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
