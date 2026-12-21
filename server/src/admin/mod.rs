//! The API behind the admin app, for the company's team.
#![allow(clippy::type_complexity)] // rows are read as tuples, right beside their SQL
pub mod access;
mod error;
mod session;
mod sign_in;
mod team;

use crate::{queue, secret, settings};
use axum::{Router, extract::{Request, State}, http::{HeaderValue, Method, header}, middleware::{Next, from_fn_with_state}, response::{IntoResponse, Response}, routing::{delete, get, post, put}};
use error::Error;
use redis::aio::ConnectionManager;
use sqlx::PgPool;
use std::sync::Arc;
use tokio::sync::Semaphore;

pub struct Admin {
    pg: PgPool,
    valkey: ConnectionManager,
    key: secret::Key,
    /// Scheme, host and port that people type, without a slash at the end.
    public_url: String,
    /// Each password check needs 19 MB, so only a few run at once.
    checking: Semaphore,
}

impl Admin {
    pub fn new(pg: PgPool, key: secret::Key, public_url: &str) -> anyhow::Result<Self> {
        Ok(Self { pg, valkey: queue::manager()?, key, public_url: public_url.trim_end_matches('/').into(), checking: Semaphore::new(4) })
    }
}

pub async fn run(pg: PgPool) -> anyhow::Result<()> {
    let admin = Admin::new(pg, secret::Key::from_env()?, &public_url())?;
    let listener = tokio::net::TcpListener::bind(settings::env("LISTEN", "127.0.0.1:18081")).await?;
    eprintln!("admin: listening on {}", listener.local_addr()?);
    axum::serve(listener, router(admin)).await?;
    Ok(())
}

pub fn public_url() -> String { settings::env("DWELL_PUBLIC_URL", "https://localhost:8443") }
pub use team::invite_owner;

pub fn router(admin: Admin) -> Router {
    let admin = Arc::new(admin);
    Router::new()
        .route("/api/health", get(|| async { "ok" }))
        .route("/api/sign-in", post(sign_in::with_password))
        .route("/api/sign-out", post(session::sign_out))
        .route("/api/invites/accept", post(team::accept_with_password))
        .route("/api/me", get(team::me))
        .route("/api/me/password", put(sign_in::change_password))
        .route("/api/team", get(team::list))
        .route("/api/team/invites", post(team::invite))
        .route("/api/team/invites/{id}", delete(team::cancel_invite))
        .route("/api/team/{id}", put(team::change).delete(team::remove))
        .route("/api/team/{id}/new-link", post(team::new_link))
        .route("/api/audit", get(team::audit_log))
        .layer(from_fn_with_state(admin.clone(), protect))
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

/// Writes down who changed what. `details` holds no names or addresses.
async fn audit(db: impl sqlx::PgExecutor<'_>, member: i32, app: Option<i32>, action: &str, details: serde_json::Value) -> sqlx::Result<()> {
    sqlx::query("INSERT INTO audit_entry (member_id, app_id, action, details) VALUES ($1, $2, $3, $4)").bind(member).bind(app).bind(action).bind(details).execute(db).await.map(drop)
}
