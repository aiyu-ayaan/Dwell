//! ClickHouse over its HTTP interface.
use crate::settings::env;
use std::{sync::Arc, time::Duration};
use tokio::sync::Semaphore;

#[derive(Clone)]
pub struct ClickHouse { http: reqwest::Client, url: String, user: String, password: String, reads: Arc<Semaphore>, wait: Duration }

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("ClickHouse did not answer: {0}")]
    Unreachable(#[from] reqwest::Error),
    #[error("ClickHouse answered {status}: {text}")]
    Refused { status: u16, text: String },
}

impl ClickHouse {
    pub fn from_env() -> Self {
        let max_reads = env("CLICKHOUSE_MAX_READS", "8").parse::<usize>().ok().filter(|&n| n > 0).unwrap_or(8);
        Self {
            http: reqwest::Client::new(),
            url: env("CLICKHOUSE_URL", "http://127.0.0.1:18123"),
            user: env("CLICKHOUSE_USER", "dwell"),
            password: env("CLICKHOUSE_PASSWORD", "dwell-dev"),
            // Caps concurrent ClickHouse reads so dashboard pages run in parallel without exhausting memory.
            reads: Arc::new(Semaphore::new(max_reads)),
            wait: Duration::from_secs(30),
        }
    }

    /// For a migration, which may have to read all events.
    pub fn patient(self) -> Self { Self { wait: Duration::from_secs(3600), ..self } }

    pub async fn query(&self, sql: &str) -> Result<String, Error> { self.send(&[], sql.to_owned()).await }

    /// Only numbers, dates and fixed words may be put into `sql`, never text from a person.
    pub async fn rows<T: serde::de::DeserializeOwned>(&self, sql: &str) -> anyhow::Result<Vec<T>> {
        self.rows_with(sql, &[]).await
    }

    /// Text goes into `values` and stands in the SQL as {name:String}. Each name begins with "param_".
    pub async fn rows_with<T: serde::de::DeserializeOwned>(&self, sql: &str, values: &[(&str, &str)]) -> anyhow::Result<Vec<T>> {
        let _turn = self.reads.acquire().await?;
        let text = self.send(&[&[("max_bytes_before_external_group_by", "500000000"),
            // Only a count that takes long is kept, for 30 seconds, as long as an open page waits before it asks again.
            ("use_query_cache", "1"), ("query_cache_ttl", "30"), ("query_cache_min_query_duration", "500"), ("query_cache_nondeterministic_function_handling", "save"),
            ("default_format", "JSONEachRow"), ("output_format_json_quote_64bit_integers", "0")], values].concat(), sql.to_owned()).await?;
        text.lines().map(|line| Ok(serde_json::from_str(line)?)).collect()
    }

    /// `rows` holds one JSON object per line.
    pub async fn insert_events(&self, rows: String) -> Result<(), Error> { self.insert("INSERT INTO events FORMAT JSONEachRow", rows).await }
    pub async fn insert_links(&self, rows: String) -> Result<(), Error> { self.insert("INSERT INTO links FORMAT JSONEachRow", rows).await }

    async fn insert(&self, into: &str, rows: String) -> Result<(), Error> {
        if rows.is_empty() { return Ok(()) }
        self.send(&[("query", into)], rows).await.map(drop)
    }

    async fn send(&self, params: &[(&str, &str)], body: String) -> Result<String, Error> {
        let answer = self.http.post(&self.url).query(&[("database", "dwell")]).query(params)
            .header("X-ClickHouse-User", &self.user).header("X-ClickHouse-Key", &self.password)
            .timeout(self.wait).body(body).send().await?;
        let status = answer.status();
        let text = answer.text().await?;
        if status.is_success() { Ok(text) } else { Err(Error::Refused { status: status.as_u16(), text }) }
    }
}
