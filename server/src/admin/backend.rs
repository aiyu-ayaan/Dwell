//! For the backend of the company: everything about one of its users, and deleting them. It has a secret key for one app and no session.
//! The user ID is in the query, where every character can be written and nginx does not log it.
use super::{Admin, access::{Member, Permission}, audit, error::Error, people};
use crate::{identity, secret};
use axum::{Json, extract::{Path, Query, State}, http::{HeaderMap, StatusCode, header}, response::IntoResponse};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;

#[derive(Deserialize)]
pub struct Of { user: String }

/// The app of the key, and the user ID.
async fn asked(admin: &Admin, headers: &HeaderMap, of: &Of) -> Result<i32, Error> {
    let key = headers.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()).and_then(|v| v.strip_prefix("Bearer ")).ok_or(Error::WrongKey)?;
    let app = sqlx::query_scalar("SELECT id FROM app WHERE server_key_hash = $1").bind(secret::hash(key)).fetch_optional(&admin.pg).await?.ok_or(Error::WrongKey)?;
    if identity::good_user(&of.user) { Ok(app) } else { Err(Error::Bad("The user ID needs 1 to 200 characters")) }
}

pub async fn export(State(admin): State<Arc<Admin>>, headers: HeaderMap, Query(of): Query<Of>) -> Result<impl IntoResponse, Error> {
    let app = asked(&admin, &headers, &of).await?;
    let someone = people::by_user(&admin, app, &of.user).await?.ok_or(Error::NotFound)?;
    Ok(([(header::CACHE_CONTROL, "no-store")], Json(people::everything(&admin, app, &someone, None).await?)))
}

/// Somebody unknown gives the same answer: a device that is offline may still know them, and what it sends later is refused.
pub async fn remove(State(admin): State<Arc<Admin>>, headers: HeaderMap, Query(of): Query<Of>) -> Result<StatusCode, Error> {
    let app = asked(&admin, &headers, &of).await?;
    let someone = people::by_user(&admin, app, &of.user).await?.unwrap_or_else(|| people::Someone::unknown(&of.user));
    people::erase(&admin, app, someone, None).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Shown once. The one before stops working.
pub async fn new_key(State(admin): State<Arc<Admin>>, member: Member, Path(app): Path<i32>) -> Result<impl IntoResponse, Error> {
    member.require_in(Permission::ChangeApp, app)?;
    let key = format!("secret_{}", secret::token());
    set_key(&admin, &member, app, Some(secret::hash(&key))).await?;
    Ok((StatusCode::CREATED, Json(json!({ "key": key }))))
}

pub async fn remove_key(State(admin): State<Arc<Admin>>, member: Member, Path(app): Path<i32>) -> Result<StatusCode, Error> {
    member.require_in(Permission::ChangeApp, app)?;
    set_key(&admin, &member, app, None).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn set_key(admin: &Admin, member: &Member, app: i32, hash: Option<Vec<u8>>) -> Result<(), Error> {
    let mut tx = admin.pg.begin().await?;
    let action = if hash.is_some() { "server-key.create" } else { "server-key.remove" };
    // Nothing to remove looks like a missing app.
    if sqlx::query("UPDATE app SET server_key_hash = $2 WHERE id = $1 AND ($2 IS NOT NULL OR server_key_hash IS NOT NULL)").bind(app).bind(hash).execute(&mut *tx).await?.rows_affected() == 0 { return Err(Error::NotFound) }
    audit(&mut *tx, member.id, Some(app), action, json!({})).await?;
    tx.commit().await?;
    Ok(())
}

#[derive(Deserialize)]
pub struct Privacy { anonymous: bool }

/// What an app saves about devices, and what people said. Counts of devices, never of people.
pub async fn privacy(State(admin): State<Arc<Admin>>, member: Member, Path(app): Path<i32>) -> Result<Json<Value>, Error> {
    member.require_in(Permission::ReadApp, app)?;
    let (anonymous, server_key): (bool, bool) = sqlx::query_as("SELECT anonymous, server_key_hash IS NOT NULL FROM app WHERE id = $1").bind(app).fetch_optional(&admin.pg).await?.ok_or(Error::NotFound)?;
    let said: Vec<(String, i64, i64)> = sqlx::query_as("SELECT p, count(*) FILTER (WHERE agreed), count(*) FILTER (WHERE NOT agreed) FROM unnest(ARRAY['analytics', 'promotions']) p LEFT JOIN consent ON app_id = $1 AND purpose = p GROUP BY p ORDER BY p").bind(app).fetch_all(&admin.pg).await?;
    Ok(Json(json!({ "anonymous": anonymous, "server_key": server_key, "consent": said.into_iter().map(|(purpose, yes, no)| json!({ "purpose": purpose, "agreed": yes, "refused": no })).collect::<Vec<_>>() })))
}

/// It counts for what arrives from now on.
pub async fn change_privacy(State(admin): State<Arc<Admin>>, member: Member, Path(app): Path<i32>, Json(form): Json<Privacy>) -> Result<StatusCode, Error> {
    member.require_in(Permission::ChangeApp, app)?;
    let mut tx = admin.pg.begin().await?;
    if sqlx::query("UPDATE app SET anonymous = $2 WHERE id = $1").bind(app).bind(form.anonymous).execute(&mut *tx).await?.rows_affected() == 0 { return Err(Error::NotFound) }
    audit(&mut *tx, member.id, Some(app), if form.anonymous { "privacy.anonymous" } else { "privacy.devices" }, json!({})).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Deletions that should be finished by now. An app that is gone has no name, and only owners see it.
pub async fn overdue(State(admin): State<Arc<Admin>>, member: Member) -> Result<Json<Value>, Error> {
    let rows: Vec<(i32, Option<String>, i64, chrono::DateTime<chrono::Utc>)> = sqlx::query_as("SELECT d.app_id, a.name, count(*), min(d.requested_at) FROM deletion d LEFT JOIN app a ON a.id = d.app_id WHERE d.finished_at IS NULL AND d.due_at < now() GROUP BY 1, 2 ORDER BY 1").fetch_all(&admin.pg).await?;
    let mine = rows.into_iter().filter(|(app, name, ..)| if name.is_some() { member.role_in(*app).is_some() } else { member.require(Permission::ManageTeam).is_ok() });
    Ok(Json(mine.map(|(app, name, count, since)| json!({ "app": app, "name": name, "count": count, "since": since.to_rfc3339() })).collect()))
}
