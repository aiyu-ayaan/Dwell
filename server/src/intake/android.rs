//! Android has to prove which build it is, when the app says so. See attest.rs.
use super::{Intake, later};
use crate::{apps::AppInfo, attest, builds, secret::Key};
use axum::{Json, extract::State, http::{HeaderMap, StatusCode}, response::{IntoResponse, Response}};
use base64::{Engine, engine::general_purpose::STANDARD};
use dwell_contract::Platform;
use serde::Deserialize;
use serde_json::json;
use std::{collections::HashSet, sync::Arc};

fn now() -> i64 { chrono::Utc::now().timestamp() }

impl Intake {
    /// 503, never 401 or 403: a library keeps what it has and tries again, so nothing is lost while a build waits to be allowed.
    pub(super) fn proven(&self, app: &AppInfo, platform: Platform, headers: &HeaderMap) -> Result<(), Response> {
        let Some(allowed) = &app.only_builds else { return Ok(()) };
        // Otherwise a request could say it is from the web and need no proof.
        if !app.platforms.iter().any(|p| p == platform.name()) { return Err(later(3600)) }
        if platform != Platform::Android { return Ok(()) }
        let Some(key) = &self.key else { eprintln!("intake: Android builds cannot prove themselves without DWELL_SECRET_KEY"); return Err(later(60)) };
        let pass = headers.get("x-dwell-pass").and_then(|v| v.to_str().ok()).and_then(|v| attest::read_pass(key, app.id, v, now()));
        // Looked up each time, so a build that is removed stops at once.
        if pass.is_some_and(|(package, signer)| allowed.contains(&format!("{package} {signer}"))) { return Ok(()) }
        // Long, so that a build that cannot prove itself does not send everything again each minute. The library asks sooner.
        let mut answer = later(3600);
        answer.headers_mut().insert("x-dwell-challenge", attest::challenge(key, app.id, now()).parse().expect("digits and base64"));
        Err(answer)
    }
}

#[derive(Deserialize)]
pub struct Proof { challenge: String, /** DER in base64, the new key first. */ chain: Vec<String> }

/// The chain is looked at and dropped. It is never stored or logged.
pub async fn attest(State(intake): State<Arc<Intake>>, headers: HeaderMap, Json(proof): Json<Proof>) -> Response {
    let app = match intake.app(&headers) { Ok(app) => app, Err(answer) => return answer };
    let no = |status: StatusCode, why: &str| (status, Json(json!({ "error": why }))).into_response();
    let Some(allowed) = &app.only_builds else { return no(StatusCode::UNPROCESSABLE_ENTITY, "off") };
    let Some(key) = &intake.key else { return later(60) };
    if !attest::challenge_is_ours(key, app.id, &proof.challenge, now()) { return no(StatusCode::UNPROCESSABLE_ENTITY, "challenge") }
    let Ok(chain) = proof.chain.iter().map(|c| STANDARD.decode(c)).collect::<Result<Vec<_>, _>>() else { return no(StatusCode::UNPROCESSABLE_ENTITY, "chain") };
    let revoked = intake.revoked.read().unwrap().clone();
    let phone = match attest::verify(&chain, proof.challenge.as_bytes(), &intake.roots, &revoked, now()) {
        Ok(phone) => phone,
        Err(why) => return no(StatusCode::UNPROCESSABLE_ENTITY, &format!("{why:?}").to_lowercase()),
    };
    let (pass, seen) = judge(key, app.id, allowed, &phone, now());
    // Not waited for: passes are given also while PostgreSQL is down.
    let pg = intake.pg.clone();
    tokio::spawn(async move { if let Err(e) = builds::seen(&pg, seen).await { eprintln!("intake: Android build not written down: {e}") } });
    match pass {
        Some(pass) => Json(json!({ "pass": pass, "expires_in": attest::PASS_SECONDS })).into_response(),
        None => no(StatusCode::CONFLICT, "not_listed"),
    }
}

/// The pass of a proven phone, if its build is listed, and what to write down for the team, so that they can allow it.
fn judge(key: &Key, app: i32, allowed: &HashSet<String>, phone: &attest::Attested, now: i64) -> (Option<String>, Vec<(i32, String, String)>) {
    let pairs: Vec<(&String, &String)> = phone.packages.iter().filter(|p| builds::package(p)).flat_map(|p| phone.signers.iter().map(move |s| (p, s))).take(4).collect();
    let listed = pairs.iter().find(|(p, s)| allowed.contains(&format!("{p} {s}"))).copied();
    let seen = listed.map_or(pairs, |one| vec![one]).into_iter().map(|(p, s)| (app, p.clone(), s.clone())).collect();
    (listed.map(|(package, signer)| attest::pass(key, app, package, signer, now)), seen)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_proven_phone_gets_a_pass_only_for_a_listed_build() {
        let key = Key::new(&STANDARD.encode([1; 32])).unwrap();
        let signer = "ab".repeat(32);
        let phone = attest::Attested { packages: vec!["a.other".into(), "a.b".into()], signers: vec![signer.clone()] };
        let (pass, seen) = judge(&key, 7, &HashSet::from([format!("a.b {signer}")]), &phone, 100);
        assert_eq!(attest::read_pass(&key, 7, &pass.unwrap(), 100), Some(("a.b".into(), signer.clone())));
        assert_eq!(seen, [(7, "a.b".into(), signer.clone())]);
        let (pass, seen) = judge(&key, 7, &HashSet::new(), &phone, 100);
        assert!(pass.is_none() && seen.len() == 2, "{seen:?}");
    }
}
