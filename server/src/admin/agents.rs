//! Tokens for AI agents. A member makes their own, sees each once, and can end it. The database keeps only its hash.
use super::{Admin, access::Member, audit, error::Error};
use crate::secret;
use axum::{Json, extract::{Path, State}, http::StatusCode, response::IntoResponse};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;

pub const PREFIX: &str = "dwell_agent_";
const MOST: i64 = 20;

type Row = (i32, String, bool, chrono::DateTime<chrono::Utc>, Option<chrono::DateTime<chrono::Utc>>);

pub async fn list(State(admin): State<Arc<Admin>>, member: Member) -> Result<Json<Value>, Error> {
    let rows: Vec<Row> = sqlx::query_as("SELECT id, name, can_change, created_at, last_used FROM agent_token WHERE member_id = $1 ORDER BY id DESC").bind(member.id).fetch_all(&admin.pg).await?;
    Ok(Json(rows.into_iter().map(|(id, name, can_change, created, used)| json!({ "id": id, "name": name, "can_change": can_change, "created_at": created.to_rfc3339(), "last_used": used.map(|t| t.to_rfc3339()) })).collect()))
}

#[derive(Deserialize)]
pub struct New { name: String, #[serde(default)] can_change: bool }

pub async fn create(State(admin): State<Arc<Admin>>, member: Member, Json(form): Json<New>) -> Result<impl IntoResponse, Error> {
    let name = form.name.trim();
    if name.is_empty() || name.chars().count() > 60 || name.contains('\0') { return Err(Error::Bad("Give it a name of up to 60 characters")) }
    let token = format!("{PREFIX}{}", secret::token());
    let mut tx = admin.pg.begin().await?;
    let have: i64 = sqlx::query_scalar("SELECT count(*) FROM agent_token WHERE member_id = $1").bind(member.id).fetch_one(&mut *tx).await?;
    if have >= MOST { return Err(Error::Conflict("You have 20 agents. Remove one that you no longer use")) }
    sqlx::query("INSERT INTO agent_token (member_id, name, token_hash, can_change) VALUES ($1, $2, $3, $4)").bind(member.id).bind(name).bind(secret::hash(&token)).bind(form.can_change).execute(&mut *tx).await?;
    audit(&mut *tx, member.id, None, "agent.create", json!({ "can_change": form.can_change })).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(json!({ "token": token }))))
}

/// Somebody else's looks like one that does not exist.
pub async fn remove(State(admin): State<Arc<Admin>>, member: Member, Path(id): Path<i32>) -> Result<StatusCode, Error> {
    let mut tx = admin.pg.begin().await?;
    if sqlx::query("DELETE FROM agent_token WHERE id = $1 AND member_id = $2").bind(id).bind(member.id).execute(&mut *tx).await?.rows_affected() == 0 { return Err(Error::NotFound) }
    audit(&mut *tx, member.id, None, "agent.remove", json!({})).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
