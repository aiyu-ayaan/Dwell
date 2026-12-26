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

/// Keys of phones that leaked, read while an app asks for proof. Only a list is downloaded, nothing is sent.
/// shortcut: read again every hour, and nothing counts as revoked until the first time it works.
pub async fn keep_reading_revoked(pg: PgPool, http: reqwest::Client) {
    let mut read = None::<std::time::Instant>;
    loop {
        if read.is_none_or(|t| t.elapsed().as_secs() > 3600) {
            match read_revoked(&pg, &http).await {
                Ok(true) => read = Some(std::time::Instant::now()),
                Ok(false) => {}
                Err(e) => eprintln!("admin: list of revoked Android keys not read: {e}"),
            }
        }
        tokio::time::sleep(std::time::Duration::from_secs(60)).await;
    }
}

/// False: no app asks for proof, so nothing is downloaded.
async fn read_revoked(pg: &PgPool, http: &reqwest::Client) -> anyhow::Result<bool> {
    #[derive(serde::Deserialize)]
    struct List { entries: std::collections::HashMap<String, serde_json::Value> }
    if !sqlx::query_scalar::<_, bool>("SELECT EXISTS (SELECT 1 FROM app WHERE only_listed_builds)").fetch_one(pg).await? { return Ok(false) }
    let list: List = http.get("https://android.googleapis.com/attestation/status").send().await?.error_for_status()?.json().await?;
    let serials: Vec<String> = list.entries.into_keys().collect();
    // Only added to: a key that once leaked is never good again, and a short answer takes nothing back.
    sqlx::query("INSERT INTO revoked_key (serial) SELECT unnest($1::text[]) ON CONFLICT DO NOTHING").bind(serials).execute(pg).await?;
    Ok(true)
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
