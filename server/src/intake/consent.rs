//! What people allow. Straight to PostgreSQL, never through the queue.
use super::{Intake, check::LATEST_CLOCK, later};
use crate::{consent, identity::Refused};
use axum::{Json, extract::State, http::{HeaderMap, StatusCode}, response::{IntoResponse, Response}};
use dwell_contract::{Consent, ConsentAnswer};
use std::sync::Arc;

pub async fn save(State(intake): State<Arc<Intake>>, headers: HeaderMap, Json(said): Json<Consent>) -> Response {
    let app = match intake.app(&headers) { Ok(app) => app, Err(answer) => return answer };
    // A no from a phone that cannot prove anything must still count on the person's other devices.
    if said.choices.iter().any(|c| c.agreed) && let Err(answer) = intake.proven(&app, said.platform, &headers) { return answer }
    let good = !said.install.is_nil() && (1..=10).contains(&said.choices.len()) && said.choices.iter().map(|c| c.at).chain([said.sent_at]).all(|t| (0..LATEST_CLOCK).contains(&t));
    if !good { return StatusCode::UNPROCESSABLE_ENTITY.into_response() }
    match consent::save(&intake.pg, app.id, &said, chrono::Utc::now()).await {
        Ok(refused_purposes) => Json(ConsentAnswer { install: said.install, refused_purposes }).into_response(),
        Err(Refused::Platform | Refused::Taken) => StatusCode::UNPROCESSABLE_ENTITY.into_response(),
        Err(Refused::Database(e)) => { eprintln!("intake: consent not saved: {e}"); later(5) }
    }
}
