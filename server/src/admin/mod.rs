//! The API behind the admin app, for the company's team.
#![allow(clippy::type_complexity)] // rows are read as tuples, right beside their SQL
pub mod access;
mod agents;
mod apps;
mod backend;
mod builds;
mod channels;
mod controls;
mod error;
mod events;
mod factor;
mod feedback;
mod fields;
mod logins;
mod mcp;
mod pages;
mod people;
mod providers;
mod reports;
mod session;
mod sign_in;
mod team;

use crate::{clickhouse::ClickHouse, queue, secret, settings};
use axum::{Extension, Router, extract::{Request, State}, http::{HeaderValue, Method, header}, middleware::{Next, from_fn_with_state}, response::{IntoResponse, Response}, routing::{any, delete, get, post, put}};
use error::Error;
use redis::aio::ConnectionManager;
use sqlx::PgPool;
use std::sync::Arc;
use tokio::sync::Semaphore;
use tower_http::compression::CompressionLayer;

pub struct Admin {
    pg: PgPool,
    ch: ClickHouse,
    valkey: ConnectionManager,
    key: secret::Key,
    http: reqwest::Client,
    logins: logins::Reader,
    /// Scheme, host and port that people type, without a slash at the end.
    public_url: String,
    /// Each password check needs 19 MB, so only a few run at once.
    checking: Semaphore,
}

impl Admin {
    pub fn new(pg: PgPool, key: secret::Key, public_url: &str) -> anyhow::Result<Self> {
        Ok(Self { pg, ch: ClickHouse::from_env(), valkey: queue::manager()?, key, http: providers::client()?, logins: Reader::new(vec![])?, public_url: public_url.trim_end_matches('/').into(), checking: Semaphore::new(4) })
    }

    /// Lets it read the keys of login services in networks of the company too.
    pub fn reaching(mut self, networks: Vec<ipnet::IpNet>) -> anyhow::Result<Self> { self.logins = Reader::new(networks)?; Ok(self) }
}

pub async fn run(pg: PgPool) -> anyhow::Result<()> {
    let networks = settings::env("LOGIN_NETWORKS", "").split(',').map(str::trim).filter(|n| !n.is_empty()).map(|n| n.parse()).collect::<Result<_, _>>()?;
    let admin = Admin::new(pg.clone(), secret::Key::from_env()?, &public_url())?.reaching(networks)?;
    tokio::spawn(admin.logins.clone().keep_reading(pg.clone()));
    tokio::spawn(channels::keep_sending(pg.clone(), secret::Key::from_env()?, admin.logins.clone(), admin.public_url.clone()));
    tokio::spawn(crate::builds::keep_reading_revoked(pg, admin.http.clone()));
    let listener = tokio::net::TcpListener::bind(settings::env("LISTEN", "127.0.0.1:18081")).await?;
    eprintln!("admin: listening on {}", listener.local_addr()?);
    axum::serve(listener, router(admin, settings::env("ADMIN_FILES", "admin/dist"))).await?;
    Ok(())
}

pub fn public_url() -> String { settings::env("DWELL_PUBLIC_URL", "https://localhost:8443") }
pub use factor::reset_second_factor;
pub use channels::send_due;
pub use logins::Reader;
pub use team::{create_owner, invite_owner};

fn api() -> Router<Arc<Admin>> {
    Router::new()
        .route("/api/health", get(|| async { "ok" }))
        .route("/api/sign-in", get(providers::list).post(sign_in::with_password))
        .route("/api/sign-in/code", post(factor::with_code))
        .route("/api/sign-in/{id}/start", post(providers::start))
        .route("/api/sign-in/{id}/callback", get(providers::callback))
        .route("/api/sign-up", post(team::sign_up))
        .route("/api/sign-out", post(session::sign_out))
        .route("/api/invites/accept", post(team::accept_with_password))
        .route("/api/me", get(team::me))
        .route("/api/me/password", put(sign_in::change_password))
        .route("/api/me/second-factor", post(factor::begin).put(factor::turn_on).delete(factor::turn_off))
        .route("/api/me/second-factor/recovery-codes", post(factor::renew_recovery_codes))
        .route("/api/me/providers/{id}", post(providers::connect).delete(providers::disconnect))
        .route("/api/me/agents", get(agents::list).post(agents::create))
        .route("/api/me/agents/{id}", delete(agents::remove))
        .route("/api/channels", get(channels::list).post(channels::add))
        .route("/api/channels/{id}", put(channels::change).delete(channels::remove))
        .route("/api/channels/{id}/test", post(channels::test))
        .route("/api/providers", post(providers::add))
        .route("/api/providers/{id}", put(providers::change_secret).delete(providers::remove))
        .route("/api/apps", get(apps::list).post(apps::create))
        .route("/api/apps/{id}", put(apps::change).delete(apps::remove))
        .route("/api/apps/{id}/size", get(apps::size))
        .route("/api/apps/{id}/keys", get(apps::keys).post(apps::add_key))
        .route("/api/apps/{id}/android-builds", get(builds::list).post(builds::allow).put(builds::require))
        .route("/api/apps/{id}/android-builds/{package}/{sha256}", delete(builds::remove))
        .route("/api/apps/{id}/connect-file", get(apps::connect_file))
        .route("/api/apps/{id}/keys/{key}", delete(apps::revoke_key))
        .route("/api/apps/{id}/sign-in-key", post(apps::new_sign_in_key).delete(apps::remove_sign_in_key))
        .route("/api/apps/{id}/server-key", post(backend::new_key).delete(backend::remove_key))
        .route("/api/apps/{id}/privacy", get(backend::privacy).put(backend::change_privacy))
        .route("/api/overdue-deletions", get(backend::overdue))
        .route("/api/apps/{id}/login", get(logins::show).put(logins::change).delete(logins::remove))
        .route("/api/apps/{id}/login/test", post(logins::test))
        .route("/api/controls", get(controls::list))
        .route("/api/apps/{id}/controls", post(controls::create))
        .route("/api/apps/{id}/controls/{key}", put(controls::change).delete(controls::remove))
        .route("/api/apps/{id}/deleted-controls", get(controls::deleted))
        .route("/api/apps/{id}/controls/{key}/restore", post(controls::restore))
        .route("/api/apps/{id}/controls/{key}/preview", post(controls::preview))
        .route("/api/apps/{id}/controls/{key}/history", get(controls::history))
        .route("/api/apps/{id}/events", get(events::list).post(events::add).delete(events::stop))
        .route("/api/apps/{id}/events/{name}", put(events::describe).delete(events::forget))
        .route("/api/apps/{id}/fields", get(fields::list))
        .route("/api/apps/{id}/fields/{key}", put(fields::describe).delete(fields::forget))
        .route("/api/feedback", get(feedback::list))
        .route("/api/feedback/ratings", get(feedback::ratings))
        .route("/api/apps/{id}/feedback/{item}", put(feedback::mark).delete(feedback::remove))
        .route("/api/reports", get(reports::overview))
        .route("/api/reports/usage", get(reports::usage))
        .route("/api/reports/event", get(reports::event))
        .route("/api/reports/funnel", get(reports::funnel))
        .route("/api/reports/devices", get(reports::devices))
        .route("/api/reports/places", get(reports::places))
        .route("/api/reports/field", get(fields::numbers))
        .route("/api/people", get(people::list))
        .route("/api/apps/{id}/people/{visitor}", get(people::show).delete(people::remove))
        .route("/api/apps/{id}/people/{visitor}/export", get(people::export))
        .route("/api/team", get(team::list).post(team::create))
        .route("/api/team/invites", post(team::invite))
        .route("/api/team/invites/{id}", delete(team::cancel_invite))
        .route("/api/team/{id}", put(team::change).delete(team::remove))
        .route("/api/team/{id}/new-link", post(team::new_link))
        .route("/api/team/{id}/second-factor", delete(factor::reset_by_owner))
        .route("/api/audit", get(team::audit_log))
}

/// `files` is the folder with the built admin app.
pub fn router(admin: Admin, files: impl AsRef<std::path::Path>) -> Router {
    let admin = Arc::new(admin);
    // The tools of /mcp call these without a cookie, as the member of their token.
    let tools: Router = api().with_state(admin.clone());
    api()
        .route("/api/{*unknown}", any(|| async { Error::NotFound }))
        .layer(from_fn_with_state(admin.clone(), protect))
        // Agents too: a token and no cookie.
        .route("/mcp", post(mcp::handle).layer(Extension(tools)))
        // Below the line above, because a backend has no page and no cookie, only its key. No other website may read it, so no CORS.
        .route("/v1/people", get(backend::export).delete(backend::remove))
        .fallback_service(pages::service(admin.clone(), files.as_ref()))
        .layer(CompressionLayer::new())
        .with_state(admin)
}

/// A browser names the page that sends a request. Other websites cannot change anything here with somebody's cookie.
async fn protect(State(admin): State<Arc<Admin>>, request: Request, next: Next) -> Response {
    let reads = matches!(*request.method(), Method::GET | Method::HEAD);
    let ours = request.headers().get(header::ORIGIN).is_some_and(|o| o.as_bytes() == admin.public_url.as_bytes());
    let mut response = if reads || ours { next.run(request).await } else { Error::Forbidden.into_response() };
    response.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

/// Writes down who changed what. Without a member it was the company's backend. `details` holds no names or addresses.
async fn audit(db: impl sqlx::PgExecutor<'_>, member: impl Into<Option<i32>>, app: Option<i32>, action: &str, details: serde_json::Value) -> sqlx::Result<()> {
    sqlx::query("INSERT INTO audit_entry (member_id, app_id, action, details) VALUES ($1, $2, $3, $4)").bind(member.into()).bind(app).bind(action).bind(details).execute(db).await.map(drop)
}
