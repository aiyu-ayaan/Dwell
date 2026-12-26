//! Who sends a request. The cookie holds a random token, the database only its hash.
use super::{Admin, access::{Member, Role}, error::Error};
use crate::secret;
use axum::{extract::{FromRequestParts, State}, http::{HeaderMap, StatusCode, header, request::Parts}, response::{AppendHeaders, IntoResponse}};
use sqlx::types::Json as Column;
use std::{collections::BTreeMap, sync::Arc};

// "__Host-": the browser takes it only over HTTPS and only from this host.
const COOKIE: &str = "__Host-dwell";
const DAYS: i64 = 30;
/// Open to somebody who still has the password an owner made.
const BEFORE_OWN_PASSWORD: [&str; 4] = ["/api/me", "/api/me/password", "/new-password", "/new-password/"];

pub fn cookie(headers: &HeaderMap, name: &str) -> Option<String> {
    headers.get_all(header::COOKIE).iter().filter_map(|v| v.to_str().ok()).flat_map(|v| v.split(';'))
        .find_map(|pair| pair.trim().split_once('=').filter(|(n, _)| *n == name).map(|(_, v)| v.to_owned()))
}

/// Lax, so that the way back from another sign-in service works.
pub fn set_cookie(name: &str, value: &str, seconds: i64) -> String { format!("{name}={value}; Path=/; Secure; HttpOnly; SameSite=Lax; Max-Age={seconds}") }

/// Signs in and returns the cookie for it.
pub async fn start(db: &mut sqlx::PgConnection, member: i32) -> sqlx::Result<String> {
    let token = secret::token();
    sqlx::query("DELETE FROM session WHERE created_at < now() - interval '30 days' OR last_used < now() - interval '7 days'").execute(&mut *db).await?;
    sqlx::query("INSERT INTO session (token_hash, member_id) VALUES ($1, $2)").bind(secret::hash(&token)).bind(member).execute(db).await?;
    Ok(set_cookie(COOKIE, &token, DAYS * 86_400))
}

/// Also the tokens of their agents, and what has begun and could still become a session: the step for a code, and the way back from a login service.
pub async fn end_all(db: &mut sqlx::PgConnection, member: i32) -> sqlx::Result<()> {
    for table in ["session", "sign_in_step", "sign_in_attempt", "agent_token"] { sqlx::query(sqlx::AssertSqlSafe(format!("DELETE FROM {table} WHERE member_id = $1"))).bind(member).execute(&mut *db).await?; }
    Ok(())
}

pub async fn sign_out(State(admin): State<Arc<Admin>>, headers: HeaderMap) -> Result<impl IntoResponse, Error> {
    if let Some(token) = cookie(&headers, COOKIE) { sqlx::query("DELETE FROM session WHERE token_hash = $1").bind(secret::hash(&token)).execute(&admin.pg).await?; }
    Ok((StatusCode::NO_CONTENT, AppendHeaders([(header::SET_COOKIE, set_cookie(COOKIE, "", 0))])))
}

/// Read again for every request, so a lost role or a removed person takes effect at once.
impl FromRequestParts<Arc<Admin>> for Member {
    type Rejection = Error;

    async fn from_request_parts(parts: &mut Parts, admin: &Arc<Admin>) -> Result<Self, Error> {
        // Put there by mcp.rs only, after it checked a token. Nothing that comes over the network can set it.
        if let Some(member) = parts.extensions.get::<Member>() { return Ok(member.clone()) }
        let token = secret::hash(&cookie(&parts.headers, COOKIE).ok_or(Error::NotSignedIn)?);
        let (id, name, email, role, Column(apps), must_change_password, old): (i32, String, String, Option<Role>, Column<BTreeMap<i32, Role>>, bool, bool) = sqlx::query_as(
            "SELECT m.id, m.name, m.email, m.role, coalesce((SELECT jsonb_object_agg(app_id, role) FROM app_role WHERE member_id = m.id), '{}'), m.must_change_password, s.last_used < now() - interval '1 hour'
             FROM session s JOIN team_member m ON m.id = s.member_id
             WHERE s.token_hash = $1 AND s.created_at > now() - interval '30 days' AND s.last_used > now() - interval '7 days'")
            .bind(&token).fetch_optional(&admin.pg).await?.ok_or(Error::NotSignedIn)?;
        if old { sqlx::query("UPDATE session SET last_used = now() WHERE token_hash = $1").bind(&token).execute(&admin.pg).await?; }
        if must_change_password && !BEFORE_OWN_PASSWORD.contains(&parts.uri.path()) { return Err(Error::ChangePassword) }
        Ok(Self { id, name, email, role, apps, must_change_password })
    }
}
