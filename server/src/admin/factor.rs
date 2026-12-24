//! The second factor of people who sign in with a password: a code from an authenticator app, or a recovery code.
//! Login services ask for their own.
use super::{Admin, access::{Member, Permission}, audit, error::Error, session, sign_in, team};
use crate::{secret, totp};
use anyhow::Context;
use axum::{Json, extract::{Path, State}, http::{HeaderMap, StatusCode, header}, response::{AppendHeaders, IntoResponse, Response}};
use qrcodegen::{QrCode, QrCodeEcc};
use reqwest::Url;
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool};
use std::sync::Arc;

const COOKIE: &str = "__Host-dwell-code";
const RECOVERY_CODES: usize = 10;
const WRONG: Error = Error::Bad("The code is wrong or was used before. Wait for the next one");
const OFF: Error = Error::Conflict("Two-step sign-in is off");

/// The secret opens only for the member it was made for.
fn belongs_to(member: i32) -> String { format!("second factor {member}") }

/// Everything here takes this lock first, so two requests with the same code wait for one another.
async fn lock(db: &mut PgConnection, member: i32) -> Result<(), Error> {
    sqlx::query("SELECT FROM team_member WHERE id = $1 FOR UPDATE").bind(member).fetch_optional(db).await?.map(drop).ok_or(Error::NotFound)
}

/// Locks the member, so the answer stays true until the transaction ends.
pub async fn is_on(db: &mut PgConnection, member: i32) -> Result<bool, Error> {
    lock(db, member).await?;
    Ok(sqlx::query_scalar("SELECT EXISTS (SELECT FROM second_factor WHERE member_id = $1 AND on_since IS NOT NULL)").bind(member).fetch_one(db).await?)
}

/// After a right password, or a new one from a link. With a second factor there is no session yet, only the step for the code.
pub async fn enter(db: &mut PgConnection, member: i32) -> Result<Response, Error> {
    if !is_on(db, member).await? { return Ok((StatusCode::NO_CONTENT, AppendHeaders([(header::SET_COOKIE, session::start(db, member).await?)])).into_response()) }
    let token = secret::token();
    sqlx::query("DELETE FROM sign_in_step WHERE expires_at < now()").execute(&mut *db).await?;
    sqlx::query("INSERT INTO sign_in_step (token_hash, member_id, expires_at) VALUES ($1, $2, now() + interval '10 minutes')").bind(secret::hash(&token)).bind(member).execute(db).await?;
    Ok((AppendHeaders([(header::SET_COOKIE, session::set_cookie(COOKIE, &token, 600))]), Json(json!({ "second_factor": true }))).into_response())
}

#[derive(Deserialize)]
pub struct Code { code: String }

pub async fn with_code(State(admin): State<Arc<Admin>>, headers: HeaderMap, Json(form): Json<Code>) -> Result<impl IntoResponse, Error> {
    let token = secret::hash(&session::cookie(&headers, COOKIE).ok_or(Error::NotSignedIn)?);
    let (member, email): (i32, String) = sqlx::query_as("SELECT m.id, m.email FROM sign_in_step s JOIN team_member m ON m.id = s.member_id WHERE s.token_hash = $1 AND s.expires_at > now()").bind(&token).fetch_optional(&admin.pg).await?.ok_or(Error::NotSignedIn)?;
    let mut tx = admin.pg.begin().await?;
    check(&admin, &mut tx, (member, &email), &form.code).await?;
    if sqlx::query("DELETE FROM sign_in_step WHERE token_hash = $1").bind(&token).execute(&mut *tx).await?.rows_affected() == 0 { return Err(Error::NotSignedIn) }
    let cookie = session::start(&mut tx, member).await?;
    tx.commit().await?;
    Ok((StatusCode::NO_CONTENT, AppendHeaders([(header::SET_COOKIE, cookie), (header::SET_COOKIE, session::set_cookie(COOKIE, "", 0))])))
}

/// Uses up a code of the app or a recovery code. Guesses count for the member, whatever step or session they come from.
async fn check(admin: &Admin, db: &mut PgConnection, (member, email): (i32, &str), given: &str) -> Result<(), Error> {
    let counter = sign_in::count_attempt(admin, "code", email).await?;
    lock(db, member).await?;
    let given = plain(given);
    if is_app_code(&given) {
        let (sealed, used): (Vec<u8>, i64) = sqlx::query_as("SELECT secret, last_step FROM second_factor WHERE member_id = $1 AND on_since IS NOT NULL").bind(member).fetch_optional(&mut *db).await?.ok_or(OFF)?;
        let step = find(admin, &sealed, member, &given, used)?;
        sqlx::query("UPDATE second_factor SET last_step = $2 WHERE member_id = $1").bind(member).bind(step).execute(&mut *db).await?;
    } else {
        if sqlx::query("DELETE FROM recovery_code WHERE member_id = $1 AND code_hash = $2").bind(member).bind(secret::hash(&given)).execute(&mut *db).await?.rows_affected() == 0 { return Err(WRONG) }
        audit(&mut *db, member, None, "second-factor.recovery", json!({})).await?;
    }
    sign_in::forget_attempts(admin, &counter).await
}

/// As people type it: with spaces, dashes or capitals.
fn plain(code: &str) -> String { code.chars().filter(|c| !c.is_whitespace() && *c != '-').collect::<String>().to_lowercase() }
fn is_app_code(code: &str) -> bool { code.len() == 6 && code.bytes().all(|b| b.is_ascii_digit()) }

fn find(admin: &Admin, sealed: &[u8], member: i32, given: &str, used: i64) -> Result<i64, Error> {
    let secret = totp::from_base32(&admin.key.open(sealed, &belongs_to(member))?).context("a stored secret is not base32")?;
    totp::find(&secret, given, chrono::Utc::now().timestamp(), used).ok_or(WRONG)
}

/// 80 random bits each, so a copy of the hashes cannot be tried out.
async fn new_recovery_codes(db: &mut PgConnection, member: i32) -> sqlx::Result<Vec<String>> {
    let codes: Vec<String> = (0..RECOVERY_CODES).map(|_| totp::base32(&secret::random::<10>())).collect();
    sqlx::query("DELETE FROM recovery_code WHERE member_id = $1").bind(member).execute(&mut *db).await?;
    sqlx::query("INSERT INTO recovery_code (code_hash, member_id) SELECT unnest($1::bytea[]), $2").bind(codes.iter().map(|c| secret::hash(c)).collect::<Vec<_>>()).bind(member).execute(db).await?;
    Ok(codes.iter().map(|c| [&c[..4], &c[4..8], &c[8..12], &c[12..]].join("-")).collect())
}

// ---- In the own account

/// Makes a secret for the app. Nothing changes until a code from it is entered.
pub async fn begin(State(admin): State<Arc<Admin>>, member: Member) -> Result<Json<Value>, Error> {
    if !sqlx::query_scalar::<_, bool>("SELECT password_hash IS NOT NULL FROM team_member WHERE id = $1").bind(member.id).fetch_one(&admin.pg).await? { return Err(Error::Conflict("Set a password first. Login services ask for their own second step")) }
    let secret = totp::base32(&secret::random::<20>()).to_uppercase();
    let saved = sqlx::query("INSERT INTO second_factor (member_id, secret) VALUES ($1, $2) ON CONFLICT (member_id) DO UPDATE SET secret = excluded.secret WHERE second_factor.on_since IS NULL")
        .bind(member.id).bind(admin.key.seal(&secret, &belongs_to(member.id))).execute(&admin.pg).await?;
    if saved.rows_affected() == 0 { return Err(Error::Conflict("Two-step sign-in is already on")) }
    let mut link = Url::parse("otpauth://totp/")?;
    link.path_segments_mut().map_err(|()| anyhow::anyhow!("no path"))?.push(&format!("Dwell:{}", member.email));
    link.query_pairs_mut().append_pair("secret", &secret).append_pair("issuer", "Dwell");
    let qr = QrCode::encode_text(link.as_str(), QrCodeEcc::Medium)?;
    let dots = (0..qr.size()).flat_map(|y| (0..qr.size()).map(move |x| (x, y))).filter(|(x, y)| qr.get_module(*x, *y));
    Ok(Json(json!({ "secret": secret, "link": link.as_str(), "qr": { "size": qr.size(), "path": dots.map(|(x, y)| format!("M{x} {y}h1v1h-1z")).collect::<String>() } })))
}

#[derive(Deserialize)]
pub struct Proof { password: String, code: String }

/// The first code from the app shows that the secret arrived there. Signs out everywhere else.
pub async fn turn_on(State(admin): State<Arc<Admin>>, member: Member, Json(form): Json<Proof>) -> Result<impl IntoResponse, Error> {
    sign_in::confirm_password(&admin, &member, form.password).await?;
    let counter = sign_in::count_attempt(&admin, "code", &member.email).await?;
    let mut tx = admin.pg.begin().await?;
    lock(&mut tx, member.id).await?;
    let sealed: Vec<u8> = sqlx::query_scalar("SELECT secret FROM second_factor WHERE member_id = $1 AND on_since IS NULL").bind(member.id).fetch_optional(&mut *tx).await?.ok_or(Error::Conflict("Start the setup again"))?;
    let step = find(&admin, &sealed, member.id, &plain(&form.code), 0)?;
    sqlx::query("UPDATE second_factor SET on_since = now(), last_step = $2 WHERE member_id = $1").bind(member.id).bind(step).execute(&mut *tx).await?;
    let codes = new_recovery_codes(&mut tx, member.id).await?;
    session::end_all(&mut tx, member.id).await?;
    let cookie = session::start(&mut tx, member.id).await?;
    audit(&mut *tx, member.id, None, "second-factor.on", json!({})).await?;
    tx.commit().await?;
    sign_in::forget_attempts(&admin, &counter).await?;
    Ok((AppendHeaders([(header::SET_COOKIE, cookie)]), Json(json!({ "recovery_codes": codes }))))
}

pub async fn turn_off(State(admin): State<Arc<Admin>>, member: Member, Json(form): Json<Proof>) -> Result<StatusCode, Error> {
    sign_in::confirm_password(&admin, &member, form.password).await?;
    let mut tx = admin.pg.begin().await?;
    check(&admin, &mut tx, (member.id, &member.email), &form.code).await?;
    sqlx::query("DELETE FROM second_factor WHERE member_id = $1").bind(member.id).execute(&mut *tx).await?;
    audit(&mut *tx, member.id, None, "second-factor.off", json!({})).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// The old recovery codes stop working.
pub async fn renew_recovery_codes(State(admin): State<Arc<Admin>>, member: Member, Json(form): Json<Proof>) -> Result<Json<Value>, Error> {
    sign_in::confirm_password(&admin, &member, form.password).await?;
    let mut tx = admin.pg.begin().await?;
    check(&admin, &mut tx, (member.id, &member.email), &form.code).await?;
    let codes = new_recovery_codes(&mut tx, member.id).await?;
    audit(&mut *tx, member.id, None, "second-factor.new-codes", json!({})).await?;
    tx.commit().await?;
    Ok(Json(json!({ "recovery_codes": codes })))
}

// ---- For somebody who lost the phone and the recovery codes

async fn reset(db: &mut PgConnection, member: i32) -> Result<(), Error> {
    lock(db, member).await?;
    if sqlx::query("DELETE FROM second_factor WHERE member_id = $1 AND on_since IS NOT NULL").bind(member).execute(&mut *db).await?.rows_affected() == 0 { return Err(Error::NotFound) }
    Ok(session::end_all(db, member).await?)
}

pub async fn reset_by_owner(State(admin): State<Arc<Admin>>, member: Member, Path(id): Path<i32>) -> Result<StatusCode, Error> {
    member.require(Permission::ManageTeam)?;
    // Otherwise a session alone, without password and code, would be enough to turn it off.
    if id == member.id { return Err(Error::Conflict("Turn it off in your account, or ask another owner")) }
    let mut tx = admin.pg.begin().await?;
    reset(&mut tx, id).await?;
    audit(&mut *tx, member.id, None, "second-factor.reset", json!({ "member": id })).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// For the last owner. Only from the command line of the server.
pub async fn reset_second_factor(pg: &PgPool, email: &str) -> anyhow::Result<()> {
    let mut tx = pg.begin().await?;
    let id = team::member_with(&mut tx, email.trim()).await?.with_context(|| format!("nobody in the team has the address {email}"))?;
    match reset(&mut tx, id).await { Err(Error::NotFound) => anyhow::bail!("{email} has no second factor"), other => other.map_err(|e| anyhow::anyhow!("{e:?}"))? }
    audit(&mut *tx, id, None, "second-factor.command-line", json!({})).await?;
    Ok(tx.commit().await?)
}
