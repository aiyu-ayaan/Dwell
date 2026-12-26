//! Android builds of an app: the package and the SHA-256 of the signing certificate. What is seen here was proven by the phone, see attest.rs.
use sqlx::PgPool;

/// An app keeps so many builds that nobody allowed. Anyone can sign an app of their own and send it here.
const MOST_UNKNOWN: i64 = 20;

pub fn package(text: &str) -> bool { (1..=150).contains(&text.len()) && text.contains('.') && text.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'_') }

/// From "AB:CD:..." as the tools print it, or plain. None: it is not a SHA-256.
pub fn sha256(text: &str) -> Option<String> {
    let plain: String = text.chars().filter(|c| *c != ':' && !c.is_whitespace()).collect();
    (plain.len() == 64 && plain.bytes().all(|b| b.is_ascii_hexdigit())).then(|| plain.to_ascii_lowercase())
}

/// Writes down builds that were seen, and forgets unknown ones after 30 days.
pub async fn seen(pg: &PgPool, builds: Vec<(i32, String, String)>) -> sqlx::Result<()> {
    for (app, package, sha256) in builds {
        sqlx::query("INSERT INTO android_build (app_id, package, sha256, last_seen) SELECT id, $2, $3, now() FROM app WHERE id = $1
                AND (EXISTS (SELECT 1 FROM android_build WHERE app_id = $1 AND package = $2 AND sha256 = $3) OR (SELECT count(*) FROM android_build WHERE app_id = $1 AND allowed_at IS NULL) < $4)
            ON CONFLICT (app_id, package, sha256) DO UPDATE SET last_seen = now()").bind(app).bind(package).bind(sha256).bind(MOST_UNKNOWN).execute(pg).await?;
    }
    sqlx::query("DELETE FROM android_build WHERE allowed_at IS NULL AND last_seen < now() - interval '30 days'").execute(pg).await.map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_person_writes_is_checked() {
        let plain = "ab".repeat(32);
        assert_eq!(sha256(&["AB"; 32].join(":")), Some(plain.clone()));
        assert_eq!(sha256(&plain), Some(plain));
        assert!(sha256(&"ab".repeat(20)).is_none() && sha256(&"zz".repeat(32)).is_none());
        assert!(package("com.example.app_1") && !package("app") && !package("com.example app") && !package(""));
    }
}
