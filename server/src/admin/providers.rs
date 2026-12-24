//! Sign-in with another service: OAuth 2 with PKCE, and OpenID Connect where the service has it.
//! Nobody is found by email address, because not every service checks it. A service is connected
//! to a person only by an invite link or while signed in.
use super::{Admin, access::{Member, Permission}, audit, error::Error, factor, session, team};
use crate::secret;
use anyhow::{Context, bail, ensure};
use axum::{Json, extract::{Path, Query, State}, http::{HeaderMap, StatusCode, header}, response::{AppendHeaders, IntoResponse, Redirect, Response}};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use reqwest::Url;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use std::{sync::Arc, time::Duration};

const COOKIE: &str = "__Host-dwell-sign-in";

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize, sqlx::Type)]
#[serde(rename_all = "lowercase")]
#[sqlx(type_name = "text", rename_all = "lowercase")]
pub enum Kind { Google, Microsoft, Slack, Github, Oidc }

#[derive(sqlx::FromRow)]
struct Provider { id: i32, kind: Kind, issuer: String, client_id: String, client_secret: Vec<u8> }

impl Provider {
    async fn load(admin: &Admin, id: i32) -> Result<Self, Error> {
        sqlx::query_as("SELECT id, kind, issuer, client_id, client_secret FROM sign_in_provider WHERE id = $1").bind(id).fetch_optional(&admin.pg).await?.ok_or(Error::NotFound)
    }
    fn callback(&self, admin: &Admin) -> String { format!("{}/api/sign-in/{}/callback", admin.public_url, self.id) }
}

/// The secret opens only together with the service and the client it was entered for.
fn belongs_to(issuer: &str, client_id: &str) -> String { format!("{issuer} {client_id}") }

/// Client for other services. It does not follow redirects, so a secret goes only where it was meant to go.
pub fn client() -> reqwest::Result<reqwest::Client> { plain().build() }

pub fn plain() -> reqwest::ClientBuilder {
    reqwest::Client::builder().user_agent("dwell").timeout(Duration::from_secs(10)).redirect(reqwest::redirect::Policy::none())
}

// ---- Settings, for owners

#[derive(Deserialize)]
pub struct NewProvider { kind: Kind, name: Option<String>, issuer: Option<String>, tenant: Option<String>, client_id: String, client_secret: String }

/// The public list for the sign-in page.
pub async fn list(State(admin): State<Arc<Admin>>) -> Result<Json<Value>, Error> {
    let rows: Vec<(i32, Kind, String)> = sqlx::query_as("SELECT id, kind, name FROM sign_in_provider ORDER BY id").fetch_all(&admin.pg).await?;
    Ok(Json(rows.into_iter().map(|(id, kind, name)| json!({ "id": id, "kind": kind, "name": name })).collect()))
}

pub async fn add(State(admin): State<Arc<Admin>>, member: Member, Json(form): Json<NewProvider>) -> Result<impl IntoResponse, Error> {
    member.require(Permission::ManageTeam)?;
    if form.client_id.trim().is_empty() || form.client_secret.trim().is_empty() { return Err(Error::Bad("The client ID and secret are needed")) }
    let (name, issuer) = match form.kind {
        Kind::Google => ("Google", "https://accounts.google.com".into()),
        Kind::Slack => ("Slack", "https://slack.com".into()),
        // A company's own GitHub Enterprise server can be given.
        Kind::Github => ("GitHub", form.issuer.unwrap_or("https://github.com".into())),
        Kind::Microsoft => {
            let tenant = form.tenant.unwrap_or("common".into());
            if tenant.is_empty() || !tenant.chars().all(|c| c.is_ascii_alphanumeric() || "-.".contains(c)) { return Err(Error::Bad("This is not a Microsoft tenant")) }
            ("Microsoft", format!("https://login.microsoftonline.com/{tenant}/v2.0"))
        }
        Kind::Oidc => ("Company account", form.issuer.ok_or(Error::Bad("The address of the service is needed"))?),
    };
    let issuer = issuer.trim().trim_end_matches('/').to_owned();
    encrypted(&issuer).map_err(|_| Error::Bad("The address must start with https://"))?;
    if form.kind != Kind::Github && let Err(e) = discover(&admin, form.kind, &issuer).await {
        eprintln!("admin: {issuer}: {e:#}");
        return Err(Error::Bad("The service did not answer as expected. Check its address"))
    }
    let (client_id, name) = (form.client_id.trim(), form.name.as_deref().map(str::trim).filter(|n| !n.is_empty()).unwrap_or(name));
    let sealed = admin.key.seal(form.client_secret.trim(), &belongs_to(&issuer, client_id));
    let id: i32 = sqlx::query_scalar("INSERT INTO sign_in_provider (kind, name, issuer, client_id, client_secret) VALUES ($1, $2, $3, $4, $5) RETURNING id")
        .bind(form.kind).bind(name).bind(issuer).bind(client_id).bind(sealed).fetch_one(&admin.pg).await?;
    audit(&admin.pg, member.id, None, "provider.add", json!({ "provider": id, "kind": form.kind })).await?;
    Ok((StatusCode::CREATED, Json(json!({ "id": id, "callback": format!("{}/api/sign-in/{id}/callback", admin.public_url) }))))
}

#[derive(Deserialize)]
pub struct NewSecret { client_secret: String }

/// Secrets run out, for example after two years at Microsoft. The people stay connected.
pub async fn change_secret(State(admin): State<Arc<Admin>>, member: Member, Path(id): Path<i32>, Json(form): Json<NewSecret>) -> Result<StatusCode, Error> {
    member.require(Permission::ManageTeam)?;
    if form.client_secret.trim().is_empty() { return Err(Error::Bad("The secret is needed")) }
    let provider = Provider::load(&admin, id).await?;
    let sealed = admin.key.seal(form.client_secret.trim(), &belongs_to(&provider.issuer, &provider.client_id));
    sqlx::query("UPDATE sign_in_provider SET client_secret = $2 WHERE id = $1").bind(id).bind(sealed).execute(&admin.pg).await?;
    audit(&admin.pg, member.id, None, "provider.secret", json!({ "provider": id })).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn remove(State(admin): State<Arc<Admin>>, member: Member, Path(id): Path<i32>) -> Result<StatusCode, Error> {
    member.require(Permission::ManageTeam)?;
    if sqlx::query("DELETE FROM sign_in_provider WHERE id = $1").bind(id).execute(&admin.pg).await?.rows_affected() == 0 { return Err(Error::NotFound) }
    audit(&admin.pg, member.id, None, "provider.remove", json!({ "provider": id })).await?;
    Ok(StatusCode::NO_CONTENT)
}

// ---- Signing in

#[derive(Deserialize)]
pub struct Start { invite: Option<String> }

/// The page then goes to the returned address.
pub async fn start(State(admin): State<Arc<Admin>>, Path(id): Path<i32>, Json(form): Json<Start>) -> Result<impl IntoResponse, Error> {
    let invite = match form.invite { Some(token) => Some(team::find_invite(&admin.pg, &token).await?), None => None };
    begin(&admin, id, invite, None).await
}

/// Connects a service to the person who is signed in.
pub async fn connect(State(admin): State<Arc<Admin>>, member: Member, Path(id): Path<i32>) -> Result<impl IntoResponse, Error> {
    begin(&admin, id, None, Some(member.id)).await
}

pub async fn disconnect(State(admin): State<Arc<Admin>>, member: Member, Path(id): Path<i32>) -> Result<StatusCode, Error> {
    let mut tx = admin.pg.begin().await?;
    // The lock: two requests at once must not remove the last two ways in.
    let password: bool = sqlx::query_scalar("SELECT password_hash IS NOT NULL FROM team_member WHERE id = $1 FOR UPDATE").bind(member.id).fetch_one(&mut *tx).await?;
    if sqlx::query("DELETE FROM identity WHERE member_id = $1 AND provider_id = $2").bind(member.id).bind(id).execute(&mut *tx).await?.rows_affected() == 0 { return Err(Error::NotFound) }
    let others: i64 = sqlx::query_scalar("SELECT count(*) FROM identity WHERE member_id = $1").bind(member.id).fetch_one(&mut *tx).await?;
    if !password && others == 0 { return Err(Error::Conflict("Set a password first, or you cannot sign in any more")) }
    audit(&mut *tx, member.id, None, "identity.disconnect", json!({ "provider": id })).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn begin(admin: &Admin, id: i32, invite: Option<i32>, member: Option<i32>) -> Result<impl IntoResponse + use<>, Error> {
    let provider = Provider::load(admin, id).await?;
    let (page, scope) = match provider.kind {
        Kind::Github => (format!("{}/login/oauth/authorize", provider.issuer), "read:user"),
        kind => (discover(admin, kind, &provider.issuer).await?.authorization_endpoint, "openid email profile"),
    };
    let (state, verifier, nonce) = (secret::token(), secret::token(), secret::token());
    sqlx::query("DELETE FROM sign_in_attempt WHERE expires_at < now()").execute(&admin.pg).await?;
    sqlx::query("INSERT INTO sign_in_attempt (state_hash, provider_id, verifier, nonce, invite_id, member_id, expires_at) VALUES ($1, $2, $3, $4, $5, $6, now() + interval '10 minutes')")
        .bind(secret::hash(&state)).bind(id).bind(&verifier).bind(&nonce).bind(invite).bind(member).execute(&admin.pg).await?;
    let mut url = Url::parse(&page)?;
    url.query_pairs_mut().append_pair("response_type", "code").append_pair("client_id", &provider.client_id).append_pair("redirect_uri", &provider.callback(admin))
        .append_pair("scope", scope).append_pair("state", &state).append_pair("nonce", &nonce)
        .append_pair("code_challenge", &secret::base64_url(&secret::hash(&verifier))).append_pair("code_challenge_method", "S256");
    // The cookie ties the attempt to this browser. Otherwise somebody could be made to finish the attempt of another person.
    Ok((AppendHeaders([(header::SET_COOKIE, session::set_cookie(COOKIE, &state, 600))]), Json(json!({ "url": url.as_str() }))))
}

#[derive(Deserialize)]
pub struct Callback { code: Option<String>, state: Option<String> }

/// The other service sends the browser back here.
pub async fn callback(State(admin): State<Arc<Admin>>, Path(id): Path<i32>, headers: HeaderMap, Query(query): Query<Callback>) -> Response {
    let (to, cookie) = match finish(&admin, id, &headers, query).await {
        Ok(cookie) => ("/", Some(cookie)),
        Err(e) => {
            let to = match e {
                Error::NotFound => "/sign-in?error=not-connected",
                Error::Conflict(_) => "/sign-in?error=already-connected",
                Error::Bad(_) => "/sign-in?error=try-again",
                Error::Forbidden => "/sign-in?error=second-factor",
                e => { eprintln!("admin: sign-in with provider {id}: {e:?}"); "/sign-in?error=failed" }
            };
            (to, None)
        }
    };
    let cookies = std::iter::once(session::set_cookie(COOKIE, "", 0)).chain(cookie).map(|c| (header::SET_COOKIE, c));
    (AppendHeaders(cookies), Redirect::to(&format!("{}{to}", admin.public_url))).into_response()
}

async fn finish(admin: &Admin, id: i32, headers: &HeaderMap, query: Callback) -> Result<String, Error> {
    let again = || Error::Bad("The sign-in was cancelled or took too long");
    let state = query.state.filter(|s| session::cookie(headers, COOKIE).as_ref() == Some(s)).ok_or_else(again)?;
    // Deleted before anything else, so an attempt works once.
    let (verifier, nonce, invite, member): (String, String, Option<i32>, Option<i32>) = sqlx::query_as("DELETE FROM sign_in_attempt WHERE state_hash = $1 AND provider_id = $2 AND expires_at > now() RETURNING verifier, nonce, invite_id, member_id")
        .bind(secret::hash(&state)).bind(id).fetch_optional(&admin.pg).await?.ok_or_else(again)?;
    let code = query.code.ok_or_else(again)?;
    let provider = Provider::load(admin, id).await?;
    let person = identify(admin, &provider, &code, &verifier, &nonce).await?;

    let mut tx = admin.pg.begin().await?;
    let known: Option<i32> = sqlx::query_scalar("SELECT member_id FROM identity WHERE provider_id = $1 AND subject = $2").bind(id).bind(&person.subject).fetch_optional(&mut *tx).await?;
    let member = match (known, invite, member) {
        (Some(known), None, None) => known,
        (None, None, None) => return Err(Error::NotFound),
        (Some(known), None, Some(member)) if known == member => known,
        (Some(_), _, _) => return Err(Error::Conflict("This account belongs to somebody in the team")),
        (None, invite, member) => {
            let member = match (invite, member) {
                (Some(invite), _) => {
                    let member = team::accept(&mut tx, invite, &person.name).await?;
                    // Otherwise a link and any account at the service would replace the code. Nothing is saved, so the link still works with a password.
                    if factor::is_on(&mut tx, member).await? { return Err(Error::Forbidden) }
                    member
                }
                (None, Some(member)) => member,
                (None, None) => unreachable!("handled above"),
            };
            // Another account at the same service takes the place of the old one.
            sqlx::query("INSERT INTO identity (provider_id, subject, member_id) VALUES ($1, $2, $3) ON CONFLICT (member_id, provider_id) DO UPDATE SET subject = excluded.subject").bind(id).bind(&person.subject).bind(member).execute(&mut *tx).await?;
            audit(&mut *tx, member, None, "identity.connect", json!({ "provider": id })).await?;
            member
        }
    };
    let cookie = session::start(&mut tx, member).await?;
    tx.commit().await?;
    Ok(cookie)
}

// ---- Talking to the other service

struct Person { subject: String, name: String }

#[derive(Deserialize)]
struct Discovery { issuer: String, authorization_endpoint: String, token_endpoint: String }

/// Only HTTPS. On this computer HTTP is allowed too, for tests.
pub fn encrypted(url: &str) -> anyhow::Result<()> {
    let parsed = Url::parse(url)?;
    ensure!(parsed.scheme() == "https" || (parsed.scheme() == "http" && parsed.host_str() == Some("127.0.0.1")), "not encrypted: {url}");
    Ok(())
}

async fn discover(admin: &Admin, kind: Kind, issuer: &str) -> anyhow::Result<Discovery> {
    let found: Discovery = read(admin.http.get(format!("{issuer}/.well-known/openid-configuration"))).await?;
    // Microsoft's shared address names a placeholder. Its issuer is checked in the token.
    ensure!(kind == Kind::Microsoft || found.issuer.trim_end_matches('/') == issuer, "{issuer} calls itself {}", found.issuer);
    encrypted(&found.authorization_endpoint)?;
    encrypted(&found.token_endpoint)?;
    Ok(found)
}

async fn read<T: DeserializeOwned>(request: reqwest::RequestBuilder) -> anyhow::Result<T> {
    Ok(request.header(header::ACCEPT, "application/json").send().await?.error_for_status()?.json().await?)
}

async fn identify(admin: &Admin, provider: &Provider, code: &str, verifier: &str, nonce: &str) -> anyhow::Result<Person> {
    #[derive(Deserialize)]
    struct Tokens { id_token: Option<String>, access_token: Option<String>, error: Option<String> }
    let discovery = if provider.kind == Kind::Github { None } else { Some(discover(admin, provider.kind, &provider.issuer).await?) };
    let endpoint = discovery.as_ref().map_or_else(|| format!("{}/login/oauth/access_token", provider.issuer), |d| d.token_endpoint.clone());
    let secret = admin.key.open(&provider.client_secret, &belongs_to(&provider.issuer, &provider.client_id))?;
    let form = [("grant_type", "authorization_code"), ("code", code), ("redirect_uri", &provider.callback(admin)), ("client_id", &provider.client_id), ("client_secret", &secret), ("code_verifier", verifier)];
    let tokens: Tokens = read(admin.http.post(endpoint).form(&form)).await?;
    // GitHub and Slack answer 200 with an error.
    if let Some(error) = tokens.error { bail!("no token: {error}") }
    let Some(discovery) = discovery else { return github(admin, provider, &tokens.access_token.context("no access token")?).await };
    check(&tokens.id_token.context("no ID token")?, provider, &discovery.issuer, nonce, chrono::Utc::now().timestamp())
}

async fn github(admin: &Admin, provider: &Provider, token: &str) -> anyhow::Result<Person> {
    #[derive(Deserialize)]
    struct User { id: u64, login: String, name: Option<String> }
    let api = if provider.issuer == "https://github.com" { "https://api.github.com".into() } else { format!("{}/api/v3", provider.issuer) };
    let user: User = read(admin.http.get(format!("{api}/user")).bearer_auth(token)).await?;
    // The number stays. A login name can be given to somebody else.
    Ok(Person { subject: user.id.to_string(), name: user.name.unwrap_or(user.login) })
}

/// Checks an ID token. Its signature is not needed: it came straight from the service over HTTPS (OpenID Connect Core 3.1.3.7, point 6).
fn check(token: &str, provider: &Provider, issuer: &str, nonce: &str, now: i64) -> anyhow::Result<Person> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Audience { One(String), Many(Vec<String>) }
    #[derive(Deserialize)]
    struct Claims { iss: String, sub: String, aud: Audience, azp: Option<String>, exp: i64, nonce: Option<String>, tid: Option<String>, name: Option<String>, email: Option<String> }
    let body = token.split('.').nth(1).context("not a token")?;
    let claims: Claims = serde_json::from_slice(&URL_SAFE_NO_PAD.decode(body)?)?;
    let issuer = issuer.replace("{tenantid}", claims.tid.as_deref().unwrap_or_default());
    ensure!(claims.iss == issuer, "token is from {}, not {issuer}", claims.iss);
    let for_us = match &claims.aud { Audience::One(a) => *a == provider.client_id, Audience::Many(list) => list.contains(&provider.client_id) };
    ensure!(for_us && claims.azp.is_none_or(|a| a == provider.client_id), "token is for another client");
    ensure!(claims.exp > now - 60, "token is too old");
    ensure!(claims.nonce.as_deref() == Some(nonce), "token belongs to another sign-in");
    ensure!(!claims.sub.is_empty(), "token names nobody");
    // At Microsoft a subject is only certain to be unique together with its tenant, which is in the issuer.
    Ok(Person { subject: format!("{} {}", claims.iss, claims.sub), name: claims.name.or(claims.email).unwrap_or_default() })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn try_token(kind: Kind, issuer: &str, change: Value) -> anyhow::Result<Person> {
        let provider = Provider { id: 1, kind, issuer: issuer.into(), client_id: "us".into(), client_secret: vec![] };
        let mut claims = json!({ "iss": "https://id.example", "sub": "42", "aud": "us", "exp": 1000, "nonce": "n", "name": "Ada" });
        claims.as_object_mut().unwrap().extend(change.as_object().unwrap().clone());
        check(&format!("x.{}.x", secret::base64_url(claims.to_string().as_bytes())), &provider, issuer, "n", 900)
    }

    #[test]
    fn only_a_token_for_this_sign_in_is_accepted() {
        let ok = try_token(Kind::Oidc, "https://id.example", json!({})).unwrap();
        assert_eq!((ok.subject.as_str(), ok.name.as_str()), ("https://id.example 42", "Ada"));
        assert!(try_token(Kind::Oidc, "https://id.example", json!({ "aud": ["other", "us"], "azp": "us" })).is_ok());
        for bad in [json!({ "iss": "https://evil.example" }), json!({ "aud": "other" }), json!({ "aud": ["other"] }), json!({ "aud": ["other", "us"], "azp": "other" }), json!({ "exp": 800 }), json!({ "nonce": "old" }), json!({ "nonce": null }), json!({ "sub": "" })] {
            assert!(try_token(Kind::Oidc, "https://id.example", bad.clone()).is_err(), "{bad}");
        }
    }

    #[test]
    fn microsoft_people_are_kept_apart_by_tenant() {
        let shared = "https://login.microsoftonline.com/{tenantid}/v2.0";
        let from = |tid: &str, iss: &str| try_token(Kind::Microsoft, shared, json!({ "tid": tid, "iss": format!("https://login.microsoftonline.com/{iss}/v2.0") }));
        assert_ne!(from("a", "a").unwrap().subject, from("b", "b").unwrap().subject);
        assert!(from("a", "b").is_err());
    }

    #[test]
    fn addresses_must_be_encrypted() {
        for good in ["https://id.example", "http://127.0.0.1:9000"] { assert!(encrypted(good).is_ok(), "{good}"); }
        for bad in ["http://id.example", "http://127.0.0.1.evil.example", "ftp://id.example", "id.example", ""] { assert!(encrypted(bad).is_err(), "{bad}"); }
    }
}
