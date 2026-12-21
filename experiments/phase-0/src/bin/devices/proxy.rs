//! A network between device and server that can be broken on purpose.
use crate::url;
use axum::{Router, body::Bytes, extract::{Path, State}, http::{HeaderMap, StatusCode}, response::{Html, IntoResponse, Response}, routing::post};
use std::sync::Arc;

pub async fn proxy() {
    type Shared = Arc<(tokio::sync::RwLock<String>, reqwest::Client)>;
    async fn forward(State(s): State<Shared>, headers: HeaderMap, body: Bytes) -> Response {
        let mode = s.0.read().await.clone();
        if mode == "portal" { return Html("<html>Welcome to Hotel Wi-Fi. Please sign in.</html>").into_response() }
        let key = headers.get("x-app-key").cloned().unwrap();
        let Ok(r) = s.1.post(format!("{}/v1/batch", url())).header("x-app-key", key).header("content-type", "application/json").body(body).send().await else { return StatusCode::BAD_GATEWAY.into_response() };
        let (status, text) = (r.status().as_u16(), r.text().await.unwrap_or_default());
        // Dwell has saved the batch, but the device never hears about it.
        if mode == "lose-receipt" { return StatusCode::GATEWAY_TIMEOUT.into_response() }
        (StatusCode::from_u16(status).unwrap(), text).into_response()
    }
    let shared: Shared = Arc::new(("ok".to_string().into(), reqwest::Client::new()));
    let app = Router::new().route("/v1/batch", post(forward))
        .route("/mode/{m}", post(|State(s): State<Shared>, Path(m): Path<String>| async move { *s.0.write().await = m; }))
        .with_state(shared);
    axum::serve(tokio::net::TcpListener::bind("127.0.0.1:18081").await.unwrap(), app).await.unwrap();
}
