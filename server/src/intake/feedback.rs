//! What people write to the team. Straight to PostgreSQL, never through the queue.
use super::{Intake, later};
use axum::{Json, extract::{ConnectInfo, State}, http::{HeaderMap, StatusCode}, response::{IntoResponse, Response}};
use dwell_contract::{Feedback, FeedbackKind};
use serde_json::json;
use std::{net::SocketAddr, sync::Arc};

fn good(f: &Feedback) -> bool {
    let text = f.message.trim();
    f.score.is_none_or(|s| (1..=5).contains(&s)) && f.version.chars().count() <= 50 && f.message.chars().count() <= 5000 && !f.message.contains('\0') && !f.version.contains('\0')
        && if f.kind == FeedbackKind::Rating { f.score.is_some() } else { !text.is_empty() }
}

/// The answer names the feedback, like the receipt of a batch. Only then may the device forget it.
pub async fn save(State(intake): State<Arc<Intake>>, ConnectInfo(peer): ConnectInfo<SocketAddr>, headers: HeaderMap, Json(f): Json<Feedback>) -> Response {
    let app = match intake.app(&headers) { Ok(app) => app, Err(answer) => return answer };
    if let Err(answer) = intake.proven(&app, f.platform, &headers) { return answer }
    if !good(&f) { return StatusCode::UNPROCESSABLE_ENTITY.into_response() }
    let country = intake.place(peer, &headers, &app).country.unwrap_or_default();
    let kind = match f.kind { FeedbackKind::Problem => "problem", FeedbackKind::Idea => "idea", FeedbackKind::Rating => "rating", FeedbackKind::Other => "other" };
    let saved = sqlx::query("INSERT INTO feedback (app_id, id, install, kind, score, message, platform, version, country) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9) ON CONFLICT DO NOTHING")
        .bind(app.id).bind(f.id).bind(f.install).bind(kind).bind(f.score).bind(f.message.trim()).bind(f.platform.name()).bind(&f.version).bind(country).execute(&intake.pg).await;
    match saved {
        Ok(_) => Json(json!({ "id": f.id })).into_response(),
        Err(e) => { eprintln!("intake: feedback not saved: {e}"); later(5) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rating_needs_a_score_and_the_others_a_text() {
        let f = |kind, score, message: &str| good(&Feedback { id: uuid::Uuid::nil(), install: uuid::Uuid::nil(), platform: dwell_contract::Platform::Web, version: "1".into(), kind, score, message: message.into() });
        assert!(f(FeedbackKind::Rating, Some(5), "") && f(FeedbackKind::Problem, None, "It crashed"));
        assert!(!f(FeedbackKind::Rating, None, "Nice") && !f(FeedbackKind::Rating, Some(6), "") && !f(FeedbackKind::Problem, None, " ") && !f(FeedbackKind::Idea, None, &"x".repeat(5001)) && !f(FeedbackKind::Idea, None, "a\0b"));
    }
}
