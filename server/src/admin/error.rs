//! What the admin API answers when something is not possible.
use axum::{Json, http::{StatusCode, header}, response::{IntoResponse, Response}};

#[derive(Debug)]
pub enum Error {
    Bad(&'static str),
    NotSignedIn,
    /// Of the company's backend.
    WrongKey,
    Forbidden,
    /// The person still has the password an owner made.
    ChangePassword,
    NotFound,
    Conflict(&'static str),
    TooMany,
    /// The reason goes to the log, never to the browser.
    Internal(anyhow::Error),
}

impl<E: Into<anyhow::Error>> From<E> for Error {
    fn from(e: E) -> Self { Self::Internal(e.into()) }
}

impl IntoResponse for Error {
    fn into_response(self) -> Response {
        let (status, text) = match self {
            Self::Bad(text) => (StatusCode::BAD_REQUEST, text),
            Self::NotSignedIn => (StatusCode::UNAUTHORIZED, "Sign in first"),
            Self::WrongKey => (StatusCode::UNAUTHORIZED, "Send the secret key of the app: Authorization: Bearer secret_..."),
            Self::Forbidden => (StatusCode::FORBIDDEN, "Your role does not allow this"),
            Self::ChangePassword => (StatusCode::FORBIDDEN, "Choose your own password first"),
            Self::NotFound => (StatusCode::NOT_FOUND, "Not found"),
            Self::Conflict(text) => (StatusCode::CONFLICT, text),
            Self::TooMany => return (StatusCode::TOO_MANY_REQUESTS, [(header::RETRY_AFTER, "900")], Json(serde_json::json!({ "error": "Too many attempts. Try again in 15 minutes" }))).into_response(),
            Self::Internal(e) => { eprintln!("admin: {e:#}"); (StatusCode::INTERNAL_SERVER_ERROR, "Something went wrong") }
        };
        (status, Json(serde_json::json!({ "error": text }))).into_response()
    }
}
