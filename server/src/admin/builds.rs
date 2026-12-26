//! The Android builds of an app: whether only they are accepted, which are allowed, and which others proved themselves. See builds.rs.
use super::{Admin, access::{Member, Permission}, audit, error::Error};
use crate::builds;
use axum::{Json, extract::{Path, State}, http::StatusCode};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;

type Row = (String, String, bool, Option<chrono::DateTime<chrono::Utc>>);

pub async fn list(State(admin): State<Arc<Admin>>, member: Member, Path(app): Path<i32>) -> Result<Json<Value>, Error> {
    member.require_in(Permission::ReadApp, app)?;
    let rows: Vec<Row> = sqlx::query_as("SELECT package, sha256, allowed_at IS NOT NULL, last_seen FROM android_build WHERE app_id = $1 ORDER BY allowed_at IS NULL, package, last_seen DESC").bind(app).fetch_all(&admin.pg).await?;
    let only_listed: bool = sqlx::query_scalar("SELECT only_listed_builds FROM app WHERE id = $1").bind(app).fetch_optional(&admin.pg).await?.ok_or(Error::NotFound)?;
    let builds: Vec<Value> = rows.into_iter().map(|(package, sha256, allowed, seen)| json!({ "package": package, "sha256": sha256, "allowed": allowed, "last_seen": seen.map(|t| t.to_rfc3339()) })).collect();
    Ok(Json(json!({ "only_listed": only_listed, "builds": builds })))
}

#[derive(Deserialize)]
pub struct Rule { only_listed: bool }

pub async fn require(State(admin): State<Arc<Admin>>, member: Member, Path(app): Path<i32>, Json(rule): Json<Rule>) -> Result<StatusCode, Error> {
    member.require_in(Permission::ChangeApp, app)?;
    let mut tx = admin.pg.begin().await?;
    if sqlx::query("UPDATE app SET only_listed_builds = $2 WHERE id = $1").bind(app).bind(rule.only_listed).execute(&mut *tx).await?.rows_affected() == 0 { return Err(Error::NotFound) }
    audit(&mut *tx, member.id, Some(app), if rule.only_listed { "build.require" } else { "build.unrequire" }, json!({})).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct Build { package: String, sha256: String }

pub async fn allow(State(admin): State<Arc<Admin>>, member: Member, Path(app): Path<i32>, Json(form): Json<Build>) -> Result<StatusCode, Error> {
    member.require_in(Permission::ChangeApp, app)?;
    let package = form.package.trim();
    if !builds::package(package) { return Err(Error::Bad("Write the package name, for example com.example.app")) }
    if form.sha256.chars().filter(char::is_ascii_hexdigit).count() == 40 { return Err(Error::Bad("This is SHA-1. Copy the line SHA-256")) }
    let sha256 = builds::sha256(&form.sha256).ok_or(Error::Bad("Copy the whole line SHA-256: 32 pairs of digits and letters"))?;
    let mut tx = admin.pg.begin().await?;
    let allowed: i64 = sqlx::query_scalar("SELECT count(*) FROM android_build WHERE app_id = $1 AND allowed_at IS NOT NULL").bind(app).fetch_one(&mut *tx).await?;
    if allowed >= 100 { return Err(Error::Conflict("This app has 100 builds. Remove one that you no longer use")) }
    if sqlx::query("INSERT INTO android_build (app_id, package, sha256, allowed_at) SELECT id, $2, $3, now() FROM app WHERE id = $1 ON CONFLICT (app_id, package, sha256) DO UPDATE SET allowed_at = coalesce(android_build.allowed_at, now())")
        .bind(app).bind(package).bind(&sha256).execute(&mut *tx).await?.rows_affected() == 0 { return Err(Error::NotFound) }
    audit(&mut *tx, member.id, Some(app), "build.allow", json!({ "package": package })).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn remove(State(admin): State<Arc<Admin>>, member: Member, Path((app, package, sha256)): Path<(i32, String, String)>) -> Result<StatusCode, Error> {
    member.require_in(Permission::ChangeApp, app)?;
    let mut tx = admin.pg.begin().await?;
    if sqlx::query("DELETE FROM android_build WHERE app_id = $1 AND package = $2 AND sha256 = $3").bind(app).bind(&package).bind(sha256).execute(&mut *tx).await?.rows_affected() == 0 { return Err(Error::NotFound) }
    audit(&mut *tx, member.id, Some(app), "build.remove", json!({ "package": package })).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
