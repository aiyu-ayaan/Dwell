//! Settings come from the environment. The defaults fit docker-compose.local.db.yml.
pub fn env(name: &str, default: &str) -> String {
    std::env::var(name).ok().filter(|v| !v.is_empty()).unwrap_or_else(|| default.into())
}
pub fn database_url() -> String { env("DATABASE_URL", "postgres://dwell:dwell-dev@127.0.0.1:15432/dwell") }
pub fn valkey_url() -> String { env("VALKEY_URL", "redis://127.0.0.1:16379") }
