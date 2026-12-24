//! ClickHouse over its HTTP interface.
use crate::settings::env;
use std::{collections::HashMap, sync::{Arc, Mutex, Weak}, time::Duration};
use tokio::sync::{OnceCell, Semaphore};

/// Questions that are being answered right now.
type Asked = Arc<Mutex<HashMap<String, Weak<OnceCell<String>>>>>;

#[derive(Clone)]
pub struct ClickHouse { http: reqwest::Client, url: String, database: String, user: String, password: String, reads: Arc<Semaphore>, asked: Asked, wait: Duration, values: Vec<(String, String)> }

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("ClickHouse did not answer: {0}")]
    Unreachable(#[from] reqwest::Error),
    #[error("ClickHouse answered {status}: {text}")]
    Refused { status: u16, text: String },
}

impl ClickHouse {
    pub fn from_env() -> Self {
        let max_reads = env("CLICKHOUSE_MAX_READS", "4").parse::<usize>().ok().filter(|&n| n > 0).unwrap_or(4);
        Self {
            http: reqwest::Client::new(),
            url: env("CLICKHOUSE_URL", "http://127.0.0.1:18123"),
            database: env("CLICKHOUSE_DB", "dwell"),
            user: env("CLICKHOUSE_USER", "dwell"),
            password: env("CLICKHOUSE_PASSWORD", "dwell-dev"),
            // One count already uses all processor cores. More than 4 at once were not faster and need more memory.
            reads: Arc::new(Semaphore::new(max_reads)),
            asked: Asked::default(),
            wait: Duration::from_secs(30),
            values: vec![],
        }
    }

    /// For a migration, which may have to read all events.
    pub fn patient(self) -> Self { Self { wait: Duration::from_secs(3600), ..self } }

    /// The same databases, with these values in every question it is asked. For a condition that many questions share.
    pub fn with(&self, values: Vec<(String, String)>) -> Self { Self { values, ..self.clone() } }

    pub async fn query(&self, sql: &str) -> Result<String, Error> { self.send(&[], sql.to_owned()).await }

    /// Only numbers, dates and fixed words may be put into `sql`, never text from a person.
    pub async fn rows<T: serde::de::DeserializeOwned>(&self, sql: &str) -> anyhow::Result<Vec<T>> {
        self.rows_with(sql, &[]).await
    }

    /// Text goes into `values` and stands in the SQL as {name:String}. Each name begins with "param_".
    pub async fn rows_with<T: serde::de::DeserializeOwned>(&self, sql: &str, values: &[(&str, &str)]) -> anyhow::Result<Vec<T>> {
        // ClickHouse reads \n and \t in a value as a new line and a tab, and refuses real ones.
        let values: Vec<(&str, String)> = self.values.iter().map(|(n, v)| (n.as_str(), v.as_str())).chain(values.iter().copied())
            .map(|(n, v)| (n, v.replace('\\', "\\\\").replace('\t', "\\t").replace('\n', "\\n").replace('\0', "\\0"))).collect();
        let values: Vec<(&str, &str)> = values.iter().map(|(n, v)| (*n, v.as_str())).collect();
        // Several people who open the same page at once share one answer. Who may see it was checked before.
        let answer = {
            let mut asked = self.asked.lock().unwrap_or_else(|e| e.into_inner());
            asked.retain(|_, answer| answer.strong_count() > 0);
            let question = format!("{sql}\0{values:?}");
            asked.get(&question).and_then(Weak::upgrade).unwrap_or_else(|| { let new = Arc::default(); asked.insert(question, Arc::downgrade(&new)); new })
        };
        let text = answer.get_or_try_init(|| async {
            let _turn = self.reads.acquire().await?;
            anyhow::Ok(self.send(&[&[("max_bytes_before_external_group_by", "500000000"),
                // Only a count that takes long is kept, for 30 seconds, as long as an open page waits before it asks again.
                ("use_query_cache", "1"), ("query_cache_ttl", "30"), ("query_cache_min_query_duration", "200"), ("query_cache_nondeterministic_function_handling", "save"),
                ("default_format", "JSONEachRow"), ("output_format_json_quote_64bit_integers", "0")], &values[..]].concat(), sql.to_owned()).await?)
        }).await?;
        text.lines().map(|line| Ok(serde_json::from_str(line)?)).collect()
    }

    /// After something was deleted: no answer from before may be shown again.
    pub async fn forget_answers(&self) -> Result<(), Error> {
        self.asked.lock().unwrap_or_else(|e| e.into_inner()).clear();
        self.query("SYSTEM DROP QUERY CACHE").await.map(drop)
    }

    /// `rows` holds one JSON object per line.
    pub async fn insert_events(&self, rows: String) -> Result<(), Error> { self.insert("INSERT INTO events FORMAT JSONEachRow", rows).await }
    pub async fn insert_links(&self, rows: String) -> Result<(), Error> { self.insert("INSERT INTO links FORMAT JSONEachRow", rows).await }

    async fn insert(&self, into: &str, rows: String) -> Result<(), Error> {
        if rows.is_empty() { return Ok(()) }
        self.send(&[("query", into)], rows).await.map(drop)
    }

    async fn send(&self, params: &[(&str, &str)], body: String) -> Result<String, Error> {
        let answer = self.http.post(&self.url).query(&[("database", self.database.as_str())]).query(params)
            .header("X-ClickHouse-User", &self.user).header("X-ClickHouse-Key", &self.password)
            .timeout(self.wait).body(body).send().await?;
        let status = answer.status();
        let text = answer.text().await?;
        if status.is_success() { Ok(text) } else { Err(Error::Refused { status: status.as_u16(), text }) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[tokio::test]
    async fn the_same_question_at_the_same_time_is_asked_once() {
        #[derive(serde::Deserialize)] struct N { n: usize }
        let count = Arc::new(AtomicUsize::new(0));
        let app = axum::Router::new().fallback({ let count = count.clone(); move || async move {
            let n = count.fetch_add(1, Ordering::SeqCst) + 1;
            tokio::time::sleep(Duration::from_millis(100)).await;
            format!("{{\"n\":{n}}}")
        } });
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let ch = ClickHouse { url: format!("http://{}", listener.local_addr().unwrap()), ..ClickHouse::from_env() };
        tokio::spawn(async move { axum::serve(listener, app).await });
        let ask = |value: &'static str| { let ch = ch.clone(); async move { ch.rows_with::<N>("SELECT 1", &[("param_a", value)]).await.unwrap()[0].n } };
        let (a, b, other) = tokio::join!(ask("x"), ask("x"), ask("y"));
        assert_eq!((a == b, a == other, count.load(Ordering::SeqCst)), (true, false, 2));
        assert_eq!(ask("x").await, 3, "a later question gets a new answer");
    }
}
