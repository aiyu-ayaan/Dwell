//! Brings both databases to the current shape. Safe to run again.
use crate::clickhouse::ClickHouse;
use sqlx::PgPool;

// A released file is never changed. Add a new one.
const CLICKHOUSE: [(&str, &str); 4] = [("0001_events", include_str!("../migrations/clickhouse/0001_events.sql")), ("0002_people", include_str!("../migrations/clickhouse/0002_people.sql")),
    ("0003_visits", include_str!("../migrations/clickhouse/0003_visits.sql")), ("0004_visit_names", include_str!("../migrations/clickhouse/0004_visit_names.sql"))];

pub async fn run(pg: &PgPool, ch: &ClickHouse) -> anyhow::Result<()> {
    postgres(pg).await?;
    let ch = &ch.clone().patient();
    ch.query("CREATE TABLE IF NOT EXISTS migrations (name String, at DateTime DEFAULT now()) ENGINE = MergeTree ORDER BY name").await?;
    let done = ch.query("SELECT name FROM migrations").await?;
    for (name, sql) in CLICKHOUSE {
        if done.lines().any(|d| d == name) { continue }
        // ClickHouse has no transactions here, so every statement must be safe to repeat (IF NOT EXISTS).
        for statement in sql.split(";\n").filter(|s| !s.trim().is_empty()) { ch.query(statement).await?; }
        ch.query(&format!("INSERT INTO migrations (name) VALUES ('{name}')")).await?;
    }
    Ok(())
}

pub async fn postgres(pg: &PgPool) -> Result<(), sqlx::migrate::MigrateError> { sqlx::migrate!("migrations/postgres").run(pg).await }
