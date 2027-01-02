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

/// Never a reason to refuse feedback: the person's words matter more than a strange model name.
fn short(text: &str) -> String { text.chars().filter(|c| !c.is_control()).take(100).collect::<String>().trim().to_owned() }

/// The answer names the feedback, like the receipt of a batch. Only then may the device forget it.
pub async fn save(State(intake): State<Arc<Intake>>, ConnectInfo(peer): ConnectInfo<SocketAddr>, headers: HeaderMap, Json(f): Json<Feedback>) -> Response {
    let app = match intake.app(&headers) { Ok(app) => app, Err(answer) => return answer };
    if let Err(answer) = intake.proven(&app, f.platform, &headers) { return answer }
    if !good(&f) { return StatusCode::UNPROCESSABLE_ENTITY.into_response() }
    let country = intake.place(peer, &headers, &app).country.unwrap_or_default();
    let kind = match f.kind { FeedbackKind::Problem => "problem", FeedbackKind::Idea => "idea", FeedbackKind::Rating => "rating", FeedbackKind::Other => "other" };
    // In one step with what the team is told, so neither is there without the other. A repeated one saves nothing and tells nobody.
    let saved = sqlx::query("WITH saved AS (INSERT INTO feedback (app_id, id, install, kind, score, message, platform, version, country, system, system_version, device, language) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13) ON CONFLICT DO NOTHING RETURNING app_id, id) INSERT INTO channel_waiting (channel_id, app_id, feedback_id) SELECT c.id, s.app_id, s.id FROM saved s JOIN app a ON a.id = s.app_id AND NOT a.dev CROSS JOIN channel c WHERE NOT c.paused")
        .bind(app.id).bind(f.id).bind(f.install).bind(kind).bind(f.score).bind(f.message.trim()).bind(f.platform.name()).bind(&f.version).bind(country)
        .bind(short(&f.system)).bind(short(&f.system_version)).bind(if app.anonymous { String::new() } else { short(&f.device) }).bind(short(&f.language)).execute(&intake.pg).await;
    match saved {
        Ok(_) => Json(json!({ "id": f.id })).into_response(),
        Err(e) => { eprintln!("intake: feedback not saved: {e}"); later(5) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn older_libraries_say_nothing_about_the_device_and_a_strange_name_is_cut() {
        let old: Feedback = serde_json::from_str(r#"{"id":"00000000-0000-4000-8000-000000000001","install":"00000000-0000-4000-8000-000000000002","platform":"android","version":"1","kind":"idea","message":"x"}"#).unwrap();
        assert!(good(&old) && old.device.is_empty() && old.system.is_empty());
        assert_eq!(short(" Pixel\0 9\n"), "Pixel 9");
        assert_eq!(short(&"x".repeat(200)).len(), 100);
    }

    #[test]
    fn a_rating_needs_a_score_and_the_others_a_text() {
        let f = |kind, score, message: &str| good(&Feedback { id: uuid::Uuid::nil(), install: uuid::Uuid::nil(), platform: dwell_contract::Platform::Web, version: "1".into(), kind, score, message: message.into(), system: String::new(), system_version: String::new(), device: String::new(), language: String::new() });
        assert!(f(FeedbackKind::Rating, Some(5), "") && f(FeedbackKind::Problem, None, "It crashed"));
        assert!(!f(FeedbackKind::Rating, None, "Nice") && !f(FeedbackKind::Rating, Some(6), "") && !f(FeedbackKind::Problem, None, " ") && !f(FeedbackKind::Idea, None, &"x".repeat(5001)) && !f(FeedbackKind::Idea, None, "a\0b"));
    }
}
