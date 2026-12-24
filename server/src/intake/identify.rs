//! An app says who signed in. PostgreSQL has the link, and the queue brings a copy to the reports.
use super::{Intake, later};
use crate::{consent, deletion, identity::{self, Refused}, queue};
use axum::{Json, extract::State, http::{HeaderMap, StatusCode}, response::{IntoResponse, Response}};
use dwell_contract::Identify;
use redis::AsyncCommands;
use serde_json::json;
use std::sync::Arc;

pub async fn save(State(intake): State<Arc<Intake>>, headers: HeaderMap, Json(who): Json<Identify>) -> Response {
    let app = match intake.app(&headers) { Ok(app) => app, Err(answer) => return answer };
    // An ID of zeros is a mistake in a library, and would make many people one.
    if who.visitor.is_nil() || who.install.is_nil() { return StatusCode::UNPROCESSABLE_ENTITY.into_response() }
    let Some(sealed) = &app.sign_in_key else { return StatusCode::FORBIDDEN.into_response() };
    let Some(key) = &intake.key else { eprintln!("intake: nobody can be linked without DWELL_SECRET_KEY"); return later(60) };
    let secret = match identity::open(key, app.id, sealed) { Ok(s) => s, Err(e) => { eprintln!("intake: {e}"); return later(60) } };
    let Some(user) = identity::user(&who.token, &secret, chrono::Utc::now().timestamp()) else { return StatusCode::FORBIDDEN.into_response() };
    // An anonymous app links nobody.
    if app.anonymous { return StatusCode::FORBIDDEN.into_response() }
    match deletion::refuses(&intake.pg, app.id, &deletion::mark_user(key, app.id, &user), &who.token).await {
        Ok(false) => {}
        Ok(true) => return StatusCode::FORBIDDEN.into_response(),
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
