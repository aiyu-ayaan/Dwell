//! An app says who signed in. PostgreSQL has the link, and the queue brings a copy to the reports.
use super::{Intake, later};
use crate::{consent, deletion, identity::{self, Refused}, login, queue};
use axum::{Json, extract::State, http::{HeaderMap, StatusCode}, response::{IntoResponse, Response}};
use dwell_contract::Identify;
use redis::AsyncCommands;
use serde_json::json;
use std::sync::Arc;

pub async fn save(State(intake): State<Arc<Intake>>, headers: HeaderMap, Json(who): Json<Identify>) -> Response {
    let app = match intake.app(&headers) { Ok(app) => app, Err(answer) => return answer };
    if let Err(answer) = intake.proven(&app, who.platform, &headers) { return answer }
    // An ID of zeros is a mistake in a library, and would make many people one.
    if who.visitor.is_nil() || who.install.is_nil() { return StatusCode::UNPROCESSABLE_ENTITY.into_response() }
    let now = chrono::Utc::now().timestamp();
    // An anonymous app links nobody.
    if app.anonymous { return no("off") }
    // The token names its kind, and each kind has its own keys: the key of the company's backend, or those of the login service.
    let user = match login::algorithm(&who.token).as_deref() {
        _ if app.sign_in_key.is_none() && app.login.is_none() => return no("off"),
        Some("HS256") => {
            let Some(sealed) = &app.sign_in_key else { return no("off") };
            let Some(key) = &intake.key else { eprintln!("intake: nobody can be linked without DWELL_SECRET_KEY"); return later(60) };
            let secret = match identity::open(key, app.id, sealed) { Ok(s) => s, Err(e) => { eprintln!("intake: {e}"); return later(60) } };
            identity::user(&who.token, &secret, now)
        }
        Some("RS256" | "ES256") => { let Some(service) = &app.login else { return no("off") }; service.user(&who.token, now) }
        _ => Err(login::Refused::Algorithm),
    };
    let user = match user {
        Ok(user) => user,
        Err(login::Refused::Expired) => return no("expired"),
        // The admin service reads the keys again, then the same token can be decided.
        Err(login::Refused::NewKey) => { intake.new_keys.lock().unwrap().insert(app.id); return later(30) }
        Err(_) => return no("refused"),
    };
    let Some(key) = &intake.key else { eprintln!("intake: nobody can be linked without DWELL_SECRET_KEY"); return later(60) };
    match deletion::refuses(&intake.pg, app.id, &deletion::mark_user(key, app.id, &user), &who.token).await {
        Ok(false) => {}
        Ok(true) => return no("deleted"),
        Err(e) => { eprintln!("intake: nobody linked: {e}"); return later(5) }
    }
    let link = match identity::link(&intake.pg, app.id, &user, &who).await {
        Ok(link) => link,
        Err(Refused::Taken) => return StatusCode::CONFLICT.into_response(),
        Err(Refused::Platform) => return StatusCode::UNPROCESSABLE_ENTITY.into_response(),
        Err(Refused::Database(e)) => { eprintln!("intake: nobody linked: {e}"); return later(5) }
    };
    // If this fails the app sends the same again, and the link in PostgreSQL stays as it is.
    let line = serde_json::to_string(&link).expect("a link is always valid JSON");
    let queued: redis::RedisResult<String> = intake.valkey.clone().xadd(queue::STREAM, "*", &[(queue::LINKS, line)]).await;
    if let Err(e) = queued { eprintln!("intake: link not queued: {e}"); return later(5) }
    match consent::refused(&intake.pg, app.id, who.install, Some(who.visitor)).await {
        Ok(refused) => Json(json!({ "visitor": who.visitor, "refused_purposes": refused })).into_response(),
        Err(e) => { eprintln!("intake: consent not read: {e}"); later(5) }
    }
}

/// The same token will never do. The word says what would, see contract/README.md.
fn no(why: &str) -> Response { (StatusCode::FORBIDDEN, Json(json!({ "error": why }))).into_response() }
