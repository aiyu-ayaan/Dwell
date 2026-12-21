//! Survey answers go straight to PostgreSQL, never through the queue.
use crate::{env, later};
use axum::response::{IntoResponse, Response};
use std::time::Duration;

pub async fn answer(body: String) -> Response {
    let save = async {
        let (client, conn) = tokio_postgres::connect(&env("PG", "host=127.0.0.1 port=15432 user=postgres password=phase0 dbname=dwell connect_timeout=2"), tokio_postgres::NoTls).await?;
        tokio::spawn(conn);
        client.execute("INSERT INTO answers (body) VALUES ($1)", &[&body]).await
    };
    match tokio::time::timeout(Duration::from_secs(3), save).await { Ok(Ok(_)) => "saved".into_response(), _ => later(1) }
}
