//! Sign-in with a password.
use super::{Admin, access::Member, audit, error::Error, factor, session};
use crate::secret;
use argon2::{Argon2, PasswordHasher, PasswordVerifier, password_hash::phc::PasswordHash};
use axum::{Json, extract::State, http::{StatusCode, header}, response::{AppendHeaders, IntoResponse, Response}};
use serde::Deserialize;
use std::sync::{Arc, LazyLock};

const MOST_ATTEMPTS: u32 = 10; // in 15 minutes

#[derive(Deserialize)]
pub struct SignIn { email: String, password: String }

pub async fn with_password(State(admin): State<Arc<Admin>>, Json(form): Json<SignIn>) -> Result<Response, Error> {
    let counter = count_attempt(&admin, "sign-in", &form.email).await?;
    let found: Option<(i32, Option<String>)> = sqlx::query_as("SELECT id, password_hash FROM team_member WHERE lower(email) = lower($1)").bind(form.email.trim()).fetch_optional(&admin.pg).await?;
    let (id, hash) = found.map_or((None, None), |(id, hash)| (Some(id), hash));
    let right = verify(&admin, form.password, hash).await?;
    // The same answer for an unknown address and a wrong password, after the same work.
    let Some(id) = id.filter(|_| right) else { return Err(Error::Bad("The email address or password is wrong")) };
    forget_attempts(&admin, &counter).await?;
    let mut tx = admin.pg.begin().await?;
    let answer = factor::enter(&mut tx, id).await?;
    tx.commit().await?;
    Ok(answer)
}

/// Counted in Valkey, so all copies of this service share the number. Counted before the check, so attempts at the same moment count too.
pub async fn count_attempt(admin: &Admin, what: &str, who: &str) -> Result<String, Error> {
    let counter = format!("{what}:{}", secret::base64_url(&secret::hash(&who.trim().to_lowercase())));
    let (n,): (u32,) = redis::pipe().atomic().cmd("SET").arg(&counter).arg(0).arg("EX").arg(900).arg("NX").ignore().cmd("INCR").arg(&counter).query_async(&mut admin.valkey.clone()).await?;
    if n > MOST_ATTEMPTS { Err(Error::TooMany) } else { Ok(counter) }
}

/// After a right answer.
pub async fn forget_attempts(admin: &Admin, counter: &str) -> Result<(), Error> { Ok(redis::cmd("DEL").arg(counter).query_async(&mut admin.valkey.clone()).await?) }

/// Asks somebody who is signed in for the password again. Counts together with the attempts to sign in.
pub async fn confirm_password(admin: &Admin, member: &Member, password: String) -> Result<(), Error> {
    let counter = count_attempt(admin, "sign-in", &member.email).await?;
    let hash = sqlx::query_scalar("SELECT password_hash FROM team_member WHERE id = $1").bind(member.id).fetch_one(&admin.pg).await?;
    if !verify(admin, password, hash).await? { return Err(Error::Bad("The password is wrong")) }
    forget_attempts(admin, &counter).await
}

#[derive(Deserialize)]
pub struct NewPassword { old: Option<String>, new: String }

/// Signs out everywhere else. The password from an owner was entered a moment ago, so it is not asked for again.
pub async fn change_password(State(admin): State<Arc<Admin>>, member: Member, Json(form): Json<NewPassword>) -> Result<impl IntoResponse, Error> {
    let old: Option<String> = sqlx::query_scalar("SELECT password_hash FROM team_member WHERE id = $1").bind(member.id).fetch_one(&admin.pg).await?;
    if old.is_some() && !member.must_change_password {
        count_attempt(&admin, "sign-in", &member.email).await?;
        if !verify(&admin, form.old.unwrap_or_default(), old.clone()).await? { return Err(Error::Bad("The old password is wrong")) }
    }
    if old.is_some() && verify(&admin, form.new.clone(), old).await? { return Err(Error::Bad("Choose a password that is different from the old one")) }
    let hash = hash(&admin, form.new).await?;
    let mut tx = admin.pg.begin().await?;
    sqlx::query("UPDATE team_member SET password_hash = $2, must_change_password = false WHERE id = $1").bind(member.id).bind(hash).execute(&mut *tx).await?;
    session::end_all(&mut tx, member.id).await?;
    let cookie = session::start(&mut tx, member.id).await?;
    audit(&mut *tx, member.id, None, "password.change", serde_json::json!({})).await?;
    tx.commit().await?;
    Ok((StatusCode::NO_CONTENT, AppendHeaders([(header::SET_COOKIE, cookie)])))
}

pub async fn hash(admin: &Admin, password: String) -> Result<String, Error> {
    if password.chars().count() < 12 { return Err(Error::Bad("The password needs at least 12 characters")) }
    if password.len() > 1000 { return Err(Error::Bad("The password is too long")) }
    let _turn = admin.checking.acquire().await?;
    Ok(tokio::task::spawn_blocking(move || hash_now(&password)).await??)
}

pub fn hash_now(password: &str) -> anyhow::Result<String> { Argon2::default().hash_password(password.as_bytes()).map(|h| h.to_string()).map_err(|e| anyhow::anyhow!("{e}")) }

/// Without a hash it does the same work and says no, so the time does not tell who is in the team.
async fn verify(admin: &Admin, password: String, hash: Option<String>) -> Result<bool, Error> {
    static NOBODY: LazyLock<String> = LazyLock::new(|| Argon2::default().hash_password(secret::token().as_bytes()).expect("a token can be hashed").to_string());
    if password.len() > 1000 { return Ok(false) }
    let _turn = admin.checking.acquire().await?;
    Ok(tokio::task::spawn_blocking(move || {
        let known = hash.is_some();
        let hash = hash.unwrap_or_else(|| NOBODY.clone());
        PasswordHash::new(&hash).is_ok_and(|h| Argon2::default().verify_password(password.as_bytes(), &h).is_ok()) && known
    }).await?)
}
