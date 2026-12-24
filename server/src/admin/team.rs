//! The people of the company, their roles and invites. Dwell sends no email: an owner passes the link on.
use super::{Admin, access::{Member, Permission, Role}, audit, error::Error, factor, session, sign_in};
use crate::secret;
use axum::{Json, extract::{Path, State}, http::{StatusCode, header}, response::{AppendHeaders, IntoResponse, Response}};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool, types::Json as Column};
use std::{collections::BTreeMap, sync::Arc};

type Apps = BTreeMap<i32, Role>;

/// What somebody may do: a role for all apps, or roles for single apps, or both.
#[derive(Deserialize, Serialize)]
pub struct Access { role: Option<Role>, #[serde(default)] apps: Apps }

impl Access {
    async fn check(&self, db: &PgPool) -> Result<(), Error> {
        if self.role.is_none() && self.apps.is_empty() { return Err(Error::Bad("Choose a role or at least one app")) }
        if self.apps.values().any(|r| *r == Role::Owner) { return Err(Error::Bad("Nobody can be the owner of a single app")) }
        let ids: Vec<i32> = self.apps.keys().copied().collect();
        let known: i64 = sqlx::query_scalar("SELECT count(*) FROM app WHERE id = ANY($1)").bind(&ids).fetch_one(db).await?;
        if known == ids.len() as i64 { Ok(()) } else { Err(Error::Bad("An app does not exist")) }
    }
}

async fn save_apps(db: &mut PgConnection, member: i32, apps: &Apps) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM app_role WHERE member_id = $1").bind(member).execute(&mut *db).await?;
    for (app, role) in apps {
        // An app can be deleted between the invite and its use.
        sqlx::query("INSERT INTO app_role (member_id, app_id, role) SELECT $1, id, $3 FROM app WHERE id = $2").bind(member).bind(app).bind(role).execute(&mut *db).await?;
    }
    Ok(())
}

pub async fn me(State(admin): State<Arc<Admin>>, member: Member) -> Result<Json<Value>, Error> {
    let (password, second_factor, codes): (bool, bool, i64) = sqlx::query_as("SELECT password_hash IS NOT NULL, EXISTS (SELECT FROM second_factor WHERE member_id = $1 AND on_since IS NOT NULL), (SELECT count(*) FROM recovery_code WHERE member_id = $1) FROM team_member WHERE id = $1").bind(member.id).fetch_one(&admin.pg).await?;
    let providers: Vec<i32> = sqlx::query_scalar("SELECT provider_id FROM identity WHERE member_id = $1 ORDER BY 1").bind(member.id).fetch_all(&admin.pg).await?;
    Ok(Json(json!({ "member": member, "has_password": password, "providers": providers, "second_factor": second_factor, "recovery_codes": codes })))
}

pub async fn list(State(admin): State<Arc<Admin>>, member: Member) -> Result<Json<Value>, Error> {
    member.require(Permission::ManageTeam)?;
    let members: Vec<(i32, String, String, Option<Role>, Column<Apps>, bool, bool)> = sqlx::query_as(
        "SELECT m.id, m.name, m.email, m.role, coalesce((SELECT jsonb_object_agg(app_id, role) FROM app_role WHERE member_id = m.id), '{}'), m.must_change_password, EXISTS (SELECT FROM second_factor WHERE member_id = m.id AND on_since IS NOT NULL) FROM team_member m ORDER BY m.id").fetch_all(&admin.pg).await?;
    let members: Vec<_> = members.into_iter().map(|(id, name, email, role, Column(apps), must_change_password, second_factor)| {
        let mut m = json!(Member { id, name, email, role, apps, must_change_password });
        m["second_factor"] = second_factor.into();
        m
    }).collect();
    let invites: Vec<(i32, String, Option<Role>, Column<Apps>, chrono::DateTime<chrono::Utc>)> = sqlx::query_as("SELECT id, email, role, apps, expires_at FROM invite WHERE expires_at > now() AND member_id IS NULL ORDER BY id").fetch_all(&admin.pg).await?;
    let invites: Vec<_> = invites.into_iter().map(|(id, email, role, Column(apps), expires)| json!({ "id": id, "email": email, "role": role, "apps": apps, "expires_at": expires.to_rfc3339() })).collect();
    Ok(Json(json!({ "members": members, "invites": invites })))
}

#[derive(Deserialize)]
pub struct NewInvite { email: String, role: Option<Role>, #[serde(default)] apps: Apps }

pub async fn invite(State(admin): State<Arc<Admin>>, member: Member, Json(form): Json<NewInvite>) -> Result<impl IntoResponse, Error> {
    member.require(Permission::ManageTeam)?;
    let email = form.email.trim();
    check_email(email)?;
    let access = Access { role: form.role, apps: form.apps };
    access.check(&admin.pg).await?;
    let mut tx = admin.pg.begin().await?;
    if member_with(&mut tx, email).await?.is_some() { return Err(Error::Conflict("This person is already in the team")) }
    let (id, link) = create_invite(&mut tx, &admin.public_url, email, &access, None).await?;
    audit(&mut *tx, member.id, None, "invite.create", json!({ "invite": id, "access": access })).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(json!({ "id": id, "link": link }))))
}

fn check_email(email: &str) -> Result<(), Error> {
    if email.len() > 254 || email.split_once('@').is_none_or(|(a, b)| a.is_empty() || b.is_empty() || email.contains(char::is_whitespace)) { Err(Error::Bad("This is not an email address")) } else { Ok(()) }
}

/// Without a name the email address is shown.
async fn insert(db: &mut PgConnection, email: &str, name: &str, role: Option<Role>, password: Option<&str>, must_change: bool) -> Result<i32, Error> {
    let name = Some(name.trim()).filter(|n| !n.is_empty()).unwrap_or(email);
    sqlx::query_scalar("INSERT INTO team_member (email, name, role, password_hash, must_change_password) VALUES ($1, $2, $3, $4, $5) ON CONFLICT DO NOTHING RETURNING id")
        .bind(email).bind(name).bind(role).bind(password).bind(must_change).fetch_optional(db).await?.ok_or(Error::Conflict("This person is already in the team"))
}

pub async fn is_empty(db: impl sqlx::PgExecutor<'_>) -> sqlx::Result<bool> { sqlx::query_scalar("SELECT NOT EXISTS (SELECT FROM team_member)").fetch_one(db).await }

#[derive(Deserialize)]
pub struct SignUp { email: String, #[serde(default)] name: String, password: String }

/// Only for the very first person, who becomes the owner. Afterwards owners add people.
pub async fn sign_up(State(admin): State<Arc<Admin>>, Json(form): Json<SignUp>) -> Result<impl IntoResponse, Error> {
    const TAKEN: Error = Error::Conflict("Dwell already has an owner. Ask them to add you");
    let email = form.email.trim();
    check_email(email)?;
    if !is_empty(&admin.pg).await? { return Err(TAKEN) }
    let password = sign_in::hash(&admin, form.password).await?;
    let mut tx = admin.pg.begin().await?;
    // Of two people at the same moment, the second waits here and then is not the first any more.
    sqlx::query("LOCK TABLE team_member IN SHARE ROW EXCLUSIVE MODE").execute(&mut *tx).await?;
    if !is_empty(&mut *tx).await? { return Err(TAKEN) }
    let id = insert(&mut tx, email, &form.name, Some(Role::Owner), Some(&password), false).await?;
    let cookie = session::start(&mut tx, id).await?;
    audit(&mut *tx, id, None, "member.join", json!({})).await?;
    tx.commit().await?;
    Ok((StatusCode::NO_CONTENT, AppendHeaders([(header::SET_COOKIE, cookie)])))
}

#[derive(Deserialize)]
pub struct NewMember { email: String, #[serde(default)] name: String, role: Option<Role>, #[serde(default)] apps: Apps }

/// Instead of an invite link: a password that is shown once and has to be changed at the first sign-in.
pub async fn create(State(admin): State<Arc<Admin>>, member: Member, Json(form): Json<NewMember>) -> Result<impl IntoResponse, Error> {
    member.require(Permission::ManageTeam)?;
    let email = form.email.trim();
    check_email(email)?;
    let access = Access { role: form.role, apps: form.apps };
    access.check(&admin.pg).await?;
    let password = secret::token()[..20].to_owned(); // 120 random bits
    let hash = sign_in::hash(&admin, password.clone()).await?;
    let mut tx = admin.pg.begin().await?;
    let id = insert(&mut tx, email, &form.name, access.role, Some(&hash), true).await?;
    save_apps(&mut tx, id, &access.apps).await?;
    sqlx::query("DELETE FROM invite WHERE lower(email) = lower($1)").bind(email).execute(&mut *tx).await?;
    audit(&mut *tx, member.id, None, "member.create", json!({ "member": id, "access": access })).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(json!({ "id": id, "password": password }))))
}

/// From the command line of the server, for a local installation or a script.
pub async fn create_owner(pg: &PgPool, email: &str, password: &str) -> anyhow::Result<()> {
    anyhow::ensure!(password.chars().count() >= 8, "the password needs at least 8 characters");
    let hash = sign_in::hash_now(password)?;
    insert(&mut *pg.acquire().await?, email.trim(), "", Some(Role::Owner), Some(&hash), false).await.map(drop).map_err(|e| anyhow::anyhow!("{e:?}"))
}

pub async fn member_with(db: &mut PgConnection, email: &str) -> sqlx::Result<Option<i32>> {
    sqlx::query_scalar("SELECT id FROM team_member WHERE lower(email) = lower($1)").bind(email).fetch_optional(db).await
}

/// The link is shown once. A newer one for the same address replaces it.
async fn create_invite(db: &mut PgConnection, public_url: &str, email: &str, access: &Access, member: Option<i32>) -> sqlx::Result<(i32, String)> {
    let token = secret::token();
    sqlx::query("DELETE FROM invite WHERE lower(email) = lower($1) OR expires_at < now()").bind(email).execute(&mut *db).await?;
    let id = sqlx::query_scalar("INSERT INTO invite (token_hash, email, role, apps, member_id, expires_at) VALUES ($1, $2, $3, $4, $5, now() + interval '7 days') RETURNING id")
        .bind(secret::hash(&token)).bind(email).bind(access.role).bind(Column(&access.apps)).bind(member).fetch_one(db).await?;
    // Behind "#" the token is not sent to any server when the page opens, so it is in no log.
    Ok((id, format!("{public_url}/invite#{token}")))
}

pub async fn cancel_invite(State(admin): State<Arc<Admin>>, member: Member, Path(id): Path<i32>) -> Result<StatusCode, Error> {
    member.require(Permission::ManageTeam)?;
    if sqlx::query("DELETE FROM invite WHERE id = $1").bind(id).execute(&admin.pg).await?.rows_affected() == 0 { return Err(Error::NotFound) }
    audit(&admin.pg, member.id, None, "invite.cancel", json!({ "invite": id })).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// For somebody who cannot sign in any more.
pub async fn new_link(State(admin): State<Arc<Admin>>, member: Member, Path(id): Path<i32>) -> Result<impl IntoResponse, Error> {
    member.require(Permission::ManageTeam)?;
    let mut tx = admin.pg.begin().await?;
    let email: String = sqlx::query_scalar("SELECT email FROM team_member WHERE id = $1").bind(id).fetch_optional(&mut *tx).await?.ok_or(Error::NotFound)?;
    let (_, link) = create_invite(&mut tx, &admin.public_url, &email, &Access { role: None, apps: Apps::new() }, Some(id)).await?;
    audit(&mut *tx, member.id, None, "member.new-link", json!({ "member": id })).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(json!({ "link": link }))))
}

/// For the first owner, and for owners who lost every way in. Only from the command line of the server.
pub async fn invite_owner(pg: &PgPool, public_url: &str, email: &str) -> anyhow::Result<String> {
    let mut tx = pg.begin().await?;
    let member = member_with(&mut tx, email).await?;
    if let Some(id) = member { sqlx::query("UPDATE team_member SET role = 'owner' WHERE id = $1").bind(id).execute(&mut *tx).await?; }
    let (_, link) = create_invite(&mut tx, public_url.trim_end_matches('/'), email, &Access { role: Some(Role::Owner), apps: Apps::new() }, member).await?;
    tx.commit().await?;
    Ok(link)
}

#[derive(Deserialize)]
pub struct Accept { token: String, #[serde(default)] name: String, password: String }

pub async fn accept_with_password(State(admin): State<Arc<Admin>>, Json(form): Json<Accept>) -> Result<Response, Error> {
    // Before the costly hash, so that only people with a link cause it.
    let invite = find_invite(&admin.pg, &form.token).await?;
    let password = sign_in::hash(&admin, form.password).await?;
    let mut tx = admin.pg.begin().await?;
    let member = accept(&mut tx, invite, &form.name).await?;
    sqlx::query("UPDATE team_member SET password_hash = $2, must_change_password = false WHERE id = $1").bind(member).bind(password).execute(&mut *tx).await?;
    // A link replaces a lost password, never the second factor.
    let answer = factor::enter(&mut tx, member).await?;
    tx.commit().await?;
    Ok(answer)
}

pub async fn find_invite(pg: &PgPool, token: &str) -> Result<i32, Error> {
    sqlx::query_scalar("SELECT id FROM invite WHERE token_hash = $1 AND expires_at > now()").bind(secret::hash(token)).fetch_optional(pg).await?.ok_or(Error::Bad("This invite is used or too old. Ask for a new one"))
}

/// Uses the invite up and returns the member it is for.
pub async fn accept(db: &mut PgConnection, invite: i32, name: &str) -> Result<i32, Error> {
    let (email, role, Column(apps), member): (String, Option<Role>, Column<Apps>, Option<i32>) = sqlx::query_as("DELETE FROM invite WHERE id = $1 AND expires_at > now() RETURNING email, role, apps, member_id")
        .bind(invite).fetch_optional(&mut *db).await?.ok_or(Error::Bad("This invite is used or too old. Ask for a new one"))?;
    if let Some(id) = member {
        // Whoever had access before must sign in again.
        session::end_all(db, id).await?;
        audit(&mut *db, id, None, "member.return", json!({})).await?;
        return Ok(id)
    }
    let id = insert(db, &email, name, role, None, false).await?;
    save_apps(db, id, &apps).await?;
    audit(&mut *db, id, None, "member.join", json!({})).await?;
    Ok(id)
}

pub async fn change(State(admin): State<Arc<Admin>>, member: Member, Path(id): Path<i32>, Json(access): Json<Access>) -> Result<StatusCode, Error> {
    member.require(Permission::ManageTeam)?;
    access.check(&admin.pg).await?;
    let mut tx = admin.pg.begin().await?;
    if access.role != Some(Role::Owner) { keep_an_owner(&mut tx, id).await? }
    if sqlx::query("UPDATE team_member SET role = $2 WHERE id = $1").bind(id).bind(access.role).execute(&mut *tx).await?.rows_affected() == 0 { return Err(Error::NotFound) }
    save_apps(&mut tx, id, &access.apps).await?;
    audit(&mut *tx, member.id, None, "member.change", json!({ "member": id, "access": access })).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn remove(State(admin): State<Arc<Admin>>, member: Member, Path(id): Path<i32>) -> Result<StatusCode, Error> {
    member.require(Permission::ManageTeam)?;
    let mut tx = admin.pg.begin().await?;
    keep_an_owner(&mut tx, id).await?;
    // First the entry: somebody may remove themselves.
    audit(&mut *tx, member.id, None, "member.remove", json!({ "member": id })).await?;
    if sqlx::query("DELETE FROM team_member WHERE id = $1").bind(id).execute(&mut *tx).await?.rows_affected() == 0 { return Err(Error::NotFound) }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// The lock makes two owners who remove each other at the same moment wait for one another.
async fn keep_an_owner(db: &mut PgConnection, leaving: i32) -> Result<(), Error> {
    let owners: Vec<i32> = sqlx::query_scalar("SELECT id FROM team_member WHERE role = 'owner' ORDER BY id FOR UPDATE").fetch_all(db).await?;
    if owners == [leaving] { Err(Error::Conflict("The team needs at least one owner")) } else { Ok(()) }
}

pub async fn audit_log(State(admin): State<Arc<Admin>>, member: Member) -> Result<Json<Value>, Error> {
    member.require(Permission::ManageTeam)?;
    // shortcut: only the newest 200, add pages when the screen needs them
    let entries: Vec<(i64, chrono::DateTime<chrono::Utc>, Option<i32>, Option<i32>, String, Value)> = sqlx::query_as("SELECT id, at, member_id, app_id, action, details FROM audit_entry ORDER BY id DESC LIMIT 200").fetch_all(&admin.pg).await?;
    Ok(Json(entries.into_iter().map(|(id, at, member, app, action, details)| json!({ "id": id, "at": at.to_rfc3339(), "member": member, "app": app, "action": action, "details": details })).collect()))
}
