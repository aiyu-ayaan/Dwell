//! The login service of an app: its settings, and reading its public keys. The team's own sign-in is in providers.rs.
//! Only the admin service talks to login services. The intake finds the keys in PostgreSQL.
use super::{Admin, access::{Member, Permission}, audit, error::Error, providers::encrypted};
use crate::{location::address::is_public, login::{self, PublicKey, Refused, Service}};
use anyhow::{Context, ensure};
use axum::{Json, extract::{Path, State}, http::{StatusCode, header}};
use ipnet::IpNet;
use reqwest::{Url, dns::{Addrs, Name, Resolve, Resolving}};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use sqlx::PgPool;
use std::{net::{IpAddr, SocketAddr}, sync::Arc, time::Duration};

/// Far more than any service sends.
const MAX_ANSWER: usize = 256 * 1024;

#[derive(thiserror::Error, Debug)]
#[error("{0} is not on the public internet, see LOGIN_NETWORKS")]
pub(super) struct Inside(String);

/// Reads from addresses that people entered. It reaches the public internet and `networks`, and follows no redirects.
#[derive(Clone)]
pub struct Reader { http: reqwest::Client, allowed: Allowed }

#[derive(Clone)]
struct Allowed(Arc<[IpNet]>);

impl Allowed {
    fn contains(&self, ip: IpAddr) -> bool { let ip = ip.to_canonical(); is_public(&ip) || self.0.iter().any(|n| n.contains(&ip)) }
}

/// The connection goes to the address that was checked here, so a name cannot change its address in between.
impl Resolve for Allowed {
    fn resolve(&self, name: Name) -> Resolving {
        let allowed = self.clone();
        Box::pin(async move {
            let found: Vec<SocketAddr> = tokio::net::lookup_host((name.as_str(), 0)).await?.filter(|a| allowed.contains(a.ip())).collect();
            if found.is_empty() { return Err(Inside(name.as_str().into()).into()) }
            Ok(Box::new(found.into_iter()) as Addrs)
        })
    }
}

impl Reader {
    pub fn new(networks: Vec<IpNet>) -> reqwest::Result<Self> {
        let allowed = Allowed(networks.into());
        // A proxy would look names up itself, past the check.
        let http = super::providers::plain().no_proxy().dns_resolver(allowed.clone()).build()?;
        Ok(Self { http, allowed })
    }

    fn may(&self, url: &str) -> anyhow::Result<()> {
        encrypted(url)?;
        // An address made of numbers is never looked up.
        let url = Url::parse(url)?;
        let host = url.host_str().unwrap_or_default();
        if host.trim_matches(['[', ']']).parse().is_ok_and(|ip| !self.allowed.contains(ip)) { return Err(Inside(host.into()).into()) }
        Ok(())
    }

    /// To an address that people entered, with the same limits.
    pub(super) fn post(&self, url: &str) -> anyhow::Result<reqwest::RequestBuilder> { self.may(url)?; Ok(self.http.post(url)) }

    /// For what is not HTTP: the first address of a name that may be reached.
    pub(super) async fn address(&self, host: &str) -> anyhow::Result<IpAddr> {
        let mut found = tokio::net::lookup_host((host, 0)).await.with_context(|| format!("{host} was not found"))?;
        found.find(|a| self.allowed.contains(a.ip())).map(|a| a.ip()).ok_or_else(|| Inside(host.into()).into())
    }

    async fn get<T: DeserializeOwned>(&self, url: &str) -> anyhow::Result<T> {
        self.may(url)?;
        let mut answer = self.http.get(url).header(header::ACCEPT, "application/json").send().await?;
        ensure!(answer.status() == StatusCode::OK, "{url} answered {}", answer.status());
        let mut body = vec![];
        while let Some(part) = answer.chunk().await? { body.extend_from_slice(&part); ensure!(body.len() <= MAX_ANSWER, "{url} sent too much") }
        serde_json::from_slice(&body).with_context(|| format!("{url} sent something else"))
    }

    /// The issuer as it stands in tokens, and the keys. Auth0 has a slash at the end of its issuer, others do not.
    async fn read(&self, issuer: &str) -> anyhow::Result<(String, Vec<PublicKey>)> {
        #[derive(Deserialize)] struct Discovery { issuer: String, jwks_uri: String }
        let wanted = issuer.trim_end_matches('/');
        let found: Discovery = self.get(&format!("{wanted}/.well-known/openid-configuration")).await?;
        ensure!(found.issuer.trim_end_matches('/') == wanted, "{wanted} calls itself {}", found.issuer);
        let keys = login::usable(&self.get(&found.jwks_uri).await?);
        ensure!(!keys.is_empty(), "{} has no key for RS256 or ES256", found.jwks_uri);
        Ok((found.issuer, keys))
    }

    /// Reads the keys that are an hour old, and those of a service that seems to have a new one. Each at most once a minute.
    /// While a service cannot be reached, its last keys stay.
    pub async fn read_due(&self, pg: &PgPool) -> sqlx::Result<()> {
        // Claimed here, so several admin services do not ask twice.
        let due: Vec<(i32, String)> = sqlx::query_as("UPDATE app_login SET tried_at = now() WHERE (keys_at < now() - interval '1 hour' OR wanted_at >= keys_at) AND tried_at < now() - interval '1 minute' RETURNING app_id, issuer").fetch_all(pg).await?;
        let mut all = tokio::task::JoinSet::new();
        for (app, issuer) in due {
            let (reader, pg) = (self.clone(), pg.clone());
            all.spawn(async move {
                let (now, keys) = match reader.read(&issuer).await {
                    Ok(read) => read,
                    Err(e) => return eprintln!("admin: keys of the login service of app {app} not read, the last ones stay: {e:#}"),
                };
                // The settings may have changed in the meantime.
                let saved = sqlx::query("UPDATE app_login SET keys = $3, keys_at = tried_at WHERE app_id = $1 AND issuer = $2").bind(app).bind(now).bind(json!(keys)).execute(&pg).await;
                if let Err(e) = saved { eprintln!("admin: keys of the login service of app {app} not saved: {e}") }
            });
        }
        while all.join_next().await.is_some() {}
        Ok(())
    }

    pub(super) async fn keep_reading(self, pg: PgPool) {
        loop {
            if let Err(e) = self.read_due(&pg).await { eprintln!("admin: login services not read: {e}") }
            tokio::time::sleep(Duration::from_secs(5)).await;
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize, sqlx::Type)]
#[serde(rename_all = "lowercase")]
#[sqlx(type_name = "text", rename_all = "lowercase")]
pub enum Kind { Firebase, Auth0, Keycloak, Oidc }

/// The page makes issuer and audiences from what each service calls them.
#[derive(Deserialize)]
pub struct Login { kind: Kind, issuer: String, audiences: Vec<String> }

impl Login {
    async fn read(self, admin: &Admin) -> Result<(Kind, Service), Error> {
        let mut audiences: Vec<_> = self.audiences.iter().map(|a| a.trim().to_owned()).filter(|a| !a.is_empty()).collect();
        audiences.sort();
        audiences.dedup();
        if audiences.is_empty() { return Err(Error::Bad("The client ID is needed. Without it, tokens for other apps would count too")) }
        if audiences.len() > 20 || audiences.iter().any(|a| a.len() > 300) { return Err(Error::Bad("These are too many client IDs, or one is too long")) }
        let issuer = self.issuer.trim();
        let plain = Url::parse(issuer).is_ok_and(|u| u.query().is_none() && u.fragment().is_none() && u.username().is_empty() && u.password().is_none());
        if !plain || issuer.len() > 500 || encrypted(issuer).is_err() { return Err(Error::Bad("The address must start with https://")) }
        let keys_at = chrono::Utc::now().timestamp();
        let (issuer, keys) = admin.logins.read(issuer).await.map_err(|e| {
            eprintln!("admin: login service {issuer}: {e:#}");
            if e.chain().any(|c| c.is::<Inside>()) { Error::Bad("This address is in a private network. Whoever runs Dwell can allow it with LOGIN_NETWORKS") }
            else { Error::Bad("The service did not answer as expected. Check what you entered") }
        })?;
        Ok((self.kind, Service { issuer, audiences, keys, keys_at }))
    }
}

pub async fn show(State(admin): State<Arc<Admin>>, member: Member, Path(app): Path<i32>) -> Result<Json<Value>, Error> {
    member.require_in(Permission::ReadApp, app)?;
    let row: Option<(Kind, String, Vec<String>, chrono::DateTime<chrono::Utc>, bool)> = sqlx::query_as("SELECT kind, issuer, audiences, keys_at, keys_at < now() - interval '2 hours' FROM app_login WHERE app_id = $1").bind(app).fetch_optional(&admin.pg).await?;
    Ok(Json(row.map_or(Value::Null, |(kind, issuer, audiences, at, unreachable)| json!({ "kind": kind, "issuer": issuer, "audiences": audiences, "keys_at": at.to_rfc3339(), "unreachable": unreachable }))))
}

pub async fn change(State(admin): State<Arc<Admin>>, member: Member, Path(app): Path<i32>, Json(form): Json<Login>) -> Result<StatusCode, Error> {
    member.require_in(Permission::ChangeApp, app)?;
    let (kind, Service { issuer, audiences, keys, .. }) = form.read(&admin).await?;
    let mut tx = admin.pg.begin().await?;
    let saved = sqlx::query("INSERT INTO app_login (app_id, kind, issuer, audiences, keys) SELECT id, $2, $3, $4, $5 FROM app WHERE id = $1
        ON CONFLICT (app_id) DO UPDATE SET kind = $2, issuer = $3, audiences = $4, keys = $5, keys_at = now(), tried_at = now(), wanted_at = NULL")
        .bind(app).bind(kind).bind(issuer).bind(audiences).bind(json!(keys)).execute(&mut *tx).await?;
    if saved.rows_affected() == 0 { return Err(Error::NotFound) }
    audit(&mut *tx, member.id, Some(app), "login.change", json!({ "kind": kind })).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// People who are already linked stay linked.
pub async fn remove(State(admin): State<Arc<Admin>>, member: Member, Path(app): Path<i32>) -> Result<StatusCode, Error> {
    member.require_in(Permission::ChangeApp, app)?;
    let mut tx = admin.pg.begin().await?;
    if sqlx::query("DELETE FROM app_login WHERE app_id = $1").bind(app).execute(&mut *tx).await?.rows_affected() == 0 { return Err(Error::NotFound) }
    audit(&mut *tx, member.id, Some(app), "login.remove", json!({})).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct Try { #[serde(flatten)] login: Login, token: Option<String> }

/// Tries settings before they are saved. The token is checked and forgotten: it is not stored, logged or linked to anybody.
pub async fn test(State(admin): State<Arc<Admin>>, member: Member, Path(app): Path<i32>, Json(form): Json<Try>) -> Result<Json<Value>, Error> {
    member.require_in(Permission::ChangeApp, app)?;
    let (_, service) = form.login.read(&admin).await?;
    let token = form.token.as_deref().map(str::trim).filter(|t| !t.is_empty()).map(|token| match service.user(token, chrono::Utc::now().timestamp()) {
        Ok(user) => json!({ "user": user }),
        // The keys were read a moment ago, so a key that is missing now is not from this service.
        Err(Refused::NewKey) => json!({ "problem": Refused::Signature.to_string() }),
        Err(why) => json!({ "problem": why.to_string() }),
    });
    Ok(Json(json!({ "keys": service.keys.len(), "token": token })))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A service in the own network that would answer.
    async fn inside() -> (String, String) {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let routes = axum::Router::new().route("/", axum::routing::get(async || "{}")).route("/away", axum::routing::get(async || axum::response::Redirect::temporary("/")))
            .route("/large", axum::routing::get(async || format!("\"{}\"", "x".repeat(MAX_ANSWER))));
        tokio::spawn(async move { axum::serve(listener, routes).await });
        (format!("http://127.0.0.1:{port}"), format!("https://localhost:{port}"))
    }

    #[tokio::test]
    async fn private_addresses_are_not_reached() {
        let (number, name) = inside().await;
        let (closed, open) = (Reader::new(vec![]).unwrap(), Reader::new(vec!["127.0.0.0/8".parse().unwrap(), "::1/128".parse().unwrap()]).unwrap());
        for url in [&number, &name, "https://10.0.0.1", "https://192.168.1.1", "https://169.254.169.254/latest", "https://[::1]", "https://[::ffff:10.0.0.1]", "https://[fd00::1]", "https://2130706433"] {
            let e = closed.get::<Value>(url).await.unwrap_err();
            assert!(e.chain().any(|c| c.is::<Inside>()), "{url}: {e:#}");
        }
        assert!(open.get::<Value>(&number).await.is_ok());
        let e = open.get::<Value>(&name).await.unwrap_err();
        assert!(!e.chain().any(|c| c.is::<Inside>()), "it was reached, and speaks no HTTPS: {e:#}");
        for path in ["away", "large"] { assert!(open.get::<Value>(&format!("{number}/{path}")).await.is_err(), "{path}"); }
        assert!(open.get::<Value>("http://id.example").await.unwrap_err().to_string().starts_with("not encrypted"));
    }
}
