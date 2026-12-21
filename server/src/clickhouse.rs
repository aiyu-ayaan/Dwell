//! ClickHouse over its HTTP interface.
use crate::settings::env;
use std::time::Duration;

#[derive(Clone)]
pub struct ClickHouse { http: reqwest::Client, url: String, user: String, password: String }

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("ClickHouse did not answer: {0}")]
    Unreachable(#[from] reqwest::Error),
    #[error("ClickHouse answered {status}: {text}")]
    Refused { status: u16, text: String },
}

impl ClickHouse {
    pub fn from_env() -> Self {
        Self {
            http: reqwest::Client::new(),
            url: env("CLICKHOUSE_URL", "http://127.0.0.1:18123"),
            user: env("CLICKHOUSE_USER", "dwell"),
            password: env("CLICKHOUSE_PASSWORD", "dwell-dev"),
        }
    }

    pub async fn query(&self, sql: &str) -> Result<String, Error> { self.send(&[], sql.to_owned()).await }

    /// Only numbers, dates and fixed words may be put into `sql`, never text from a person.
    pub async fn rows<T: serde::de::DeserializeOwned>(&self, sql: &str) -> anyhow::Result<Vec<T>> {
        self.rows_with(sql, &[]).await
    }

    /// Text goes into `values` and stands in the SQL as {name:String}. Each name begins with "param_".
    pub async fn rows_with<T: serde::de::DeserializeOwned>(&self, sql: &str, values: &[(&str, &str)]) -> anyhow::Result<Vec<T>> {
        let text = self.send(&[&[("default_format", "JSONEachRow"), ("output_format_json_quote_64bit_integers", "0")], values].concat(), sql.to_owned()).await?;
        text.lines().map(|line| Ok(serde_json::from_str(line)?)).collect()
    }

    /// `rows` holds one JSON object per line.
    pub async fn insert_events(&self, rows: String) -> Result<(), Error> {
        self.send(&[("query", "INSERT INTO events FORMAT JSONEachRow")], rows).await.map(drop)
    }

    async fn send(&self, params: &[(&str, &str)], body: String) -> Result<String, Error> {
        let answer = self.http.post(&self.url).query(&[("database", "dwell")]).query(params)
            .header("X-ClickHouse-User", &self.user).header("X-ClickHouse-Key", &self.password)
            .timeout(Duration::from_secs(30)).body(body).send().await?;
        let status = answer.status();
        let text = answer.text().await?;
        if status.is_success() { Ok(text) } else { Err(Error::Refused { status: status.as_u16(), text }) }
    }
}
