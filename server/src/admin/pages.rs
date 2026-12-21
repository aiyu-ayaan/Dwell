//! The built admin app. Nobody gets a page without a session, except the pages that lead to one.
use super::{Admin, access::Member, error::Error, team};
use axum::{Router, extract::{FromRequestParts, Request, State}, http::{HeaderValue, header}, middleware::{Next, from_fn_with_state}, response::{IntoResponse, Redirect, Response}};
use std::{path::Path, sync::Arc};
use tower_http::services::ServeDir;

pub fn service(admin: Arc<Admin>, files: &Path) -> Router {
    Router::new()
        .fallback_service(ServeDir::new(files).precompressed_br().precompressed_gzip())
        .layer(from_fn_with_state(admin, guard))
}

/// A list of what is open, so that a new page is closed without anybody thinking of it. Compared before "%2e" and
/// the like are decoded: such a path is not on the list.
fn open(path: &str) -> bool {
    // Scripts, styles and fonts. They hold no data and are the same for every installation.
    matches!(path, "/sign-in" | "/sign-in/" | "/sign-up" | "/sign-up/" | "/invite" | "/invite/") || path.strip_prefix("/_astro/").is_some_and(|name| !name.contains(['/', '%']))
}

async fn guard(State(admin): State<Arc<Admin>>, request: Request, next: Next) -> Response {
    let (mut parts, body) = request.into_parts();
    let path = parts.uri.path();
    let (open, asset) = (open(path), path.starts_with("/_astro/"));
    let door = path.trim_end_matches('/').to_owned();
    let mut response = if open {
        // Sign-up is there for the first person only, and sign-in from the second on.
        match if door == "/sign-in" || door == "/sign-up" { team::is_empty(&admin.pg).await.map(Some) } else { Ok(None) } {
            Ok(Some(true)) if door == "/sign-in" => Redirect::to("/sign-up/").into_response(),
            Ok(Some(false)) if door == "/sign-up" => Redirect::to("/sign-in/").into_response(),
            Ok(_) => next.run(Request::from_parts(parts, body)).await,
            Err(e) => Error::from(e).into_response(),
        }
    } else {
        match Member::from_request_parts(&mut parts, &admin).await {
            Ok(_) => next.run(Request::from_parts(parts, body)).await,
            Err(Error::ChangePassword) => Redirect::to("/new-password/").into_response(),
            Err(Error::NotSignedIn) => Redirect::to("/sign-in/").into_response(),
            Err(e) => e.into_response(),
        }
    };
    // The names of assets change with their content. Pages must not come back from the browser's memory after signing out.
    let cache = if asset && response.status().is_success() { "public, max-age=31536000, immutable" } else { "no-store" };
    for (name, value) in [(header::CACHE_CONTROL, cache), (header::X_CONTENT_TYPE_OPTIONS, "nosniff"), (header::REFERRER_POLICY, "no-referrer"), (header::X_FRAME_OPTIONS, "DENY"), (header::CONTENT_SECURITY_POLICY, "frame-ancestors 'none'")] {
        response.headers_mut().insert(name, HeaderValue::from_static(value));
    }
    response
}
