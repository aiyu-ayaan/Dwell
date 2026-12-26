//! Takes batches from apps and puts them into the queue. It never reads analytics.
mod check;
mod consent;
mod feedback;
mod identify;

use crate::{apps::{self, AppInfo}, builds, consent as consents, controls::{self, Control, Who}, deletion, location::{address, place::{Place, Places}}, queue, secret::{self, Key}, settings};
use axum::{Json, Router, extract::{ConnectInfo, DefaultBodyLimit, Request, State}, http::{HeaderMap, HeaderName, Method, StatusCode, header}, middleware::{Next, from_fn_with_state}, response::{IntoResponse, Response}, routing::{get, post}};
use dwell_contract::{Batch, Config, ConfigRequest, Receipt};
use ipnet::IpNet;
use redis::{AsyncCommands, aio::ConnectionManager};
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use std::{collections::{HashMap, HashSet}, net::SocketAddr, sync::{Arc, Mutex, RwLock}, time::Duration};
use tokio::sync::Semaphore;
use tower_http::cors::{Any, CorsLayer};
use uuid::Uuid;

const MAX_EVENTS: usize = 1000;
const MAX_BODY: usize = 1024 * 1024;

struct Intake {
    valkey: ConnectionManager,
    pg: PgPool,
    /// None until PostgreSQL has answered once.
    keys: RwLock<Option<HashMap<String, AppInfo>>>,
    controls: RwLock<HashMap<i32, Vec<Control>>>,
    stopped: RwLock<Stopped>,
    places: Option<Places>,
    our_proxies: Vec<IpNet>,
    active: Semaphore,
    /// Opens the keys that sign tokens. Without it everything else works.
    key: Option<Key>,
    /// Apps with a token whose key is not known yet. See admin/logins.rs.
    new_keys: Mutex<HashSet<i32>>,
    /// Android builds since the last time they were written down.
    builds: Mutex<HashSet<(i32, String, String)>>,
}

/// Whose events are refused. In memory, so this works while PostgreSQL is down.
#[derive(Default)]
struct Stopped { /** Hashes, see deletion.rs. */ deleted: HashSet<Vec<u8>>, /** Visitors who said no on another device. */ refused: HashSet<(i32, Uuid)> }

pub async fn run(pg: PgPool) -> anyhow::Result<()> {
    let key = Key::from_env().inspect_err(|e| eprintln!("intake: apps cannot say who signed in: {e}")).ok();
    let routes = router(pg, key)?;
    let listener = tokio::net::TcpListener::bind(settings::env("LISTEN", "127.0.0.1:18080")).await?;
    eprintln!("intake: listening on {}", listener.local_addr()?);
    axum::serve(listener, routes.into_make_service_with_connect_info::<SocketAddr>()).await?;
    Ok(())
}

pub fn router(pg: PgPool, key: Option<Key>) -> anyhow::Result<Router> {
    let our_proxies = settings::env("TRUSTED_PROXIES", "127.0.0.0/8").split(',').map(|n| n.trim().parse()).collect::<Result<_, _>>()?;
    let file = settings::env("LOCATION_FILE", "server/data/city.mmdb");
    let places = Places::open(&file).inspect_err(|e| eprintln!("intake: no places, {file}: {e}")).ok();
    let active = Semaphore::new(settings::env("MAX_ACTIVE", "1000").parse()?);
    let intake = Arc::new(Intake { valkey: queue::manager()?, pg, keys: RwLock::new(None), controls: RwLock::default(), stopped: RwLock::default(), places, our_proxies, active, key, new_keys: Mutex::default(), builds: Mutex::default() });
    tokio::spawn(refresh(intake.clone()));

    // Any website may send, because the key decides which app it is. Nothing here can be read.
    let cors = CorsLayer::new().allow_origin(Any).allow_methods([Method::POST]).allow_headers([header::CONTENT_TYPE, header::IF_NONE_MATCH, HeaderName::from_static("x-app-key")]).expose_headers([header::ETAG, header::RETRY_AFTER]).max_age(Duration::from_secs(3600));
    Ok(Router::new()
        .route("/v1/batch", post(batch))
        .route("/v1/config", post(config))
        .route("/v1/consent", post(consent::save))
        .route("/v1/feedback", post(feedback::save))
        .route("/v1/identify", post(identify::save))
        .layer(DefaultBodyLimit::max(MAX_BODY)).layer(from_fn_with_state(intake.clone(), admit)).layer(cors)
        .route("/health", get(|| async { "ok" }))
        .with_state(intake))
}

/// A new key or a changed control takes effect within 10 seconds. While PostgreSQL is down the last known ones stay.
async fn refresh(intake: Arc<Intake>) {
    loop {
        // Keys last: an app that is let in must not get an answer without its controls.
        let stopped = async { let (deleted, refused) = tokio::try_join!(deletion::marks(&intake.pg), consents::refused_visitors(&intake.pg))?; anyhow::Ok(Stopped { deleted, refused }) };
        match tokio::try_join!(controls::load(&intake.pg), apps::keys(&intake.pg), stopped) {
            Ok((controls, keys, stopped)) => { *intake.stopped.write().unwrap() = stopped; *intake.controls.write().unwrap() = controls; *intake.keys.write().unwrap() = Some(keys) }
            Err(e) => eprintln!("intake: keys and controls not loaded: {e}"),
        }
        // One write in 10 seconds at most, however many forged tokens arrive.
        let wanted: Vec<i32> = std::mem::take(&mut *intake.new_keys.lock().unwrap()).into_iter().collect();
        if !wanted.is_empty() && let Err(e) = sqlx::query("UPDATE app_login SET wanted_at = now() WHERE app_id = ANY($1)").bind(wanted).execute(&intake.pg).await { eprintln!("intake: new keys of login services not asked for: {e}") }
        let seen: Vec<_> = std::mem::take(&mut *intake.builds.lock().unwrap()).into_iter().collect();
        if !seen.is_empty() && let Err(e) = builds::seen(&intake.pg, seen).await { eprintln!("intake: Android builds not written down: {e}") }
        tokio::time::sleep(Duration::from_secs(10)).await;
    }
}

/// Refuses at once, before reading the body, when too many requests are being handled.
/// Without this, requests outlast the devices' timeout, everyone sends again, and nothing finishes.
async fn admit(State(intake): State<Arc<Intake>>, request: Request, next: Next) -> Response {
    let Ok(_active) = intake.active.try_acquire() else { return later(5) };
    next.run(request).await
}

async fn batch(State(intake): State<Arc<Intake>>, ConnectInfo(peer): ConnectInfo<SocketAddr>, headers: HeaderMap, Json(mut batch): Json<Batch>) -> Response {
    let app = match intake.app(&headers) { Ok(app) => app, Err(answer) => return answer };
    if batch.events.len() > MAX_EVENTS { return StatusCode::PAYLOAD_TOO_LARGE.into_response() }

    let place = intake.place(peer, &headers, &app);
    let (deleted_visitors, refused_visitors) = intake.stopped(app.id, &batch).await;
    let (stopped, events) = batch.events.into_iter().partition(|e| deleted_visitors.contains(&e.visitor) || refused_visitors.contains(&e.visitor));
    batch.events = events;
    let stopped: Vec<dwell_contract::Event> = stopped;
    let (lines, mut refused) = check::rows(&batch, &app, &place, chrono::Utc::now());
    refused.extend(stopped.iter().map(|e| e.event_id));
    let accepted = lines.len();
    if accepted > 0 {
        let mut valkey = intake.valkey.clone();
        let saved: redis::RedisResult<String> = valkey.xadd(queue::STREAM, "*", &[(queue::ROWS, lines.join("\n"))]).await;
        // A full Valkey refuses too, so a full queue ends here.
        if let Err(e) = saved { eprintln!("intake: not queued: {e}"); return later(5) }
    }
    Json(Receipt { batch: batch.batch, accepted, refused, deleted_visitors, refused_visitors }).into_response()
}

/// The values for one install. They are public: anyone with the app can ask for them.
async fn config(State(intake): State<Arc<Intake>>, ConnectInfo(peer): ConnectInfo<SocketAddr>, headers: HeaderMap, Json(ask): Json<ConfigRequest>) -> Response {
    let app = match intake.app(&headers) { Ok(app) => app, Err(answer) => return answer };
    if ask.details.len() > 100 { return StatusCode::UNPROCESSABLE_ENTITY.into_response() }
    let place = intake.place(peer, &headers, &app);
    let country = place.country.as_deref().unwrap_or("");
    let who = Who { language: &ask.language, system: &ask.system, system_version: &ask.system_version, details: Some(&ask.details), ..Who::seen(ask.platform, &ask.version, country) };
    let controls = intake.controls.read().unwrap();
    let values: serde_json::Map<_, _> = controls.get(&app.id).into_iter().flatten().filter_map(|c| Some((c.key.clone(), c.setting.value_for(&c.key, &who, ask.install)?))).collect();
    let tag = tag(&values);
    if has(&headers, &tag) { return (StatusCode::NOT_MODIFIED, [(header::ETAG, tag)]).into_response() }
    ([(header::ETAG, tag)], Json(Config { values })).into_response()
}

/// Names these values. It depends only on them, so every server and every start gives the same.
fn tag(values: &serde_json::Map<String, serde_json::Value>) -> String {
    let hash = Sha256::digest(serde_json::to_vec(values).unwrap_or_default());
    format!("\"{}\"", secret::base64_url(&hash[..12]))
}

/// nginx puts W/ in front of the tag when it makes an answer smaller.
fn has(headers: &HeaderMap, tag: &str) -> bool {
    headers.get(header::IF_NONE_MATCH).and_then(|v| v.to_str().ok()).is_some_and(|v| v.split(',').any(|t| t.trim().trim_start_matches("W/") == tag))
}

impl Intake {
    /// Visitors in this batch who were deleted, and those whose person said no to analytics elsewhere.
    async fn stopped(&self, app: i32, batch: &Batch) -> (Vec<Uuid>, Vec<Uuid>) {
        let visitors: HashSet<Uuid> = batch.events.iter().map(|e| e.visitor).collect();
        let (deleted, maybe): (Vec<Uuid>, Vec<Uuid>) = {
            let known = self.stopped.read().unwrap();
            (visitors.iter().copied().filter(|v| !known.deleted.is_empty() && known.deleted.contains(&deletion::mark(app, *v))).collect(), visitors.iter().copied().filter(|v| known.refused.contains(&(app, *v))).collect())
        };
        if maybe.is_empty() { return (deleted, maybe) }
        // Somebody may have said yes again a second ago, and refused events are lost. If PostgreSQL cannot say, the last known no counts.
        let now = sqlx::query_scalar("SELECT visitor FROM refused_visitor WHERE app_id = $1 AND visitor = ANY($2) AND purpose = 'analytics'").bind(app).bind(&maybe).fetch_all(&self.pg).await.unwrap_or(maybe);
        (deleted, now)
    }

    /// Never changes the answer. Without these headers it is another platform or an older library.
    fn note_build(&self, app: i32, headers: &HeaderMap) {
        let text = |name: &str| headers.get(name).and_then(|v| v.to_str().ok());
        let (Some(package), Some(sha256)) = (text("x-android-package").filter(|p| builds::package(p)), text("x-android-cert").and_then(builds::sha256)) else { return };
        let mut seen = self.builds.lock().unwrap();
        // Made-up ones cannot fill the memory.
        if seen.len() < 1000 { seen.insert((app, package.into(), sha256)); }
    }

    fn app(&self, headers: &HeaderMap) -> Result<AppInfo, Response> {
        let app = self.key_of(headers)?;
        self.note_build(app.id, headers);
        Ok(app)
    }

    fn key_of(&self, headers: &HeaderMap) -> Result<AppInfo, Response> {
        match self.keys.read().unwrap().as_ref() {
            // Not 401: an app that gets it waits a day.
            None => Err(later(5)),
            Some(keys) => headers.get("x-app-key").and_then(|k| keys.get(k.to_str().ok()?)).cloned().ok_or_else(|| StatusCode::UNAUTHORIZED.into_response()),
        }
    }

    /// The address is used here and goes no further.
    fn place(&self, peer: SocketAddr, headers: &HeaderMap, app: &AppInfo) -> Place {
        let forwarded = headers.get_all("x-forwarded-for").iter().filter_map(|v| v.to_str().ok()).collect::<Vec<_>>().join(",");
        let find = || self.places.as_ref()?.find(address::visitor(peer.ip(), &forwarded, &self.our_proxies)?, app.detail).ok();
        find().unwrap_or_default()
    }
}

fn later(seconds: u64) -> Response {
    (StatusCode::SERVICE_UNAVAILABLE, [(header::RETRY_AFTER, seconds.to_string())]).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn an_app_that_has_the_values_is_recognised() {
        let tag_of = |v: serde_json::Value| tag(v.as_object().unwrap());
        let now = tag_of(json!({ "a": 1, "b": { "c": [true] } }));
        assert_eq!(now, tag_of(json!({ "b": { "c": [true] }, "a": 1 })), "the order does not matter");
        assert_ne!(now, tag_of(json!({ "a": 1, "b": { "c": [false] } })));
        let sent = |v: &str| HeaderMap::from_iter([(header::IF_NONE_MATCH, v.parse().unwrap())]);
        for yes in [now.clone(), format!("W/{now}"), format!("\"old\", W/{now}")] { assert!(has(&sent(&yes), &now), "{yes}"); }
        assert!(!has(&sent("\"old\""), &now) && !has(&HeaderMap::new(), &now));
    }
}
