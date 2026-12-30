//! One person on several devices. Only a sign-in links them, never an address or a kind of device.
//! The company's backend signs who it is, because anybody can send requests with the key of an app.
use crate::{consent, deletion, login::{Claims, Refused as BadToken}, secret::{self, Key}};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use dwell_contract::{Identify, Platform};
use hmac::{Hmac, KeyInit, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use sqlx::PgPool;
use uuid::Uuid;

/// One line for the table `links` in ClickHouse.
#[derive(Serialize, Debug, PartialEq, Eq)]
pub struct Link { pub app: i32, pub visitor: Uuid, pub person: Uuid }

#[derive(Debug, thiserror::Error)]
pub enum Refused {
    #[error("the visitor already belongs to another person")]
    Taken,
    #[error("the app does not run on this platform")]
    Platform,
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

fn belongs_to(app: i32) -> String { format!("sign-in:{app}") }

/// A new key for the tokens of an app. None: there is no such app. The old key stops working.
pub async fn new_key(db: impl sqlx::PgExecutor<'_>, key: &Key, app: i32) -> sqlx::Result<Option<String>> {
    let made = secret::token();
    let saved = sqlx::query("UPDATE app SET sign_in_key = $2 WHERE id = $1").bind(app).bind(key.seal(&made, &belongs_to(app))).execute(db).await?;
    Ok((saved.rows_affected() > 0).then_some(made))
}

pub fn open(key: &Key, app: i32, sealed: &[u8]) -> anyhow::Result<String> { key.open(sealed, &belongs_to(app)) }

/// The company's ID of the person, from a JWT that its backend signed with HS256. Tokens of a login service are in login.rs.
pub fn user(token: &str, key: &str, now: i64) -> Result<String, BadToken> {
    #[derive(Deserialize)] struct Head { alg: String }
    let (signed, signature) = token.rsplit_once('.').ok_or(BadToken::Form)?;
    let (head, claims) = signed.split_once('.').ok_or(BadToken::Form)?;
    let decode = |text: &str| URL_SAFE_NO_PAD.decode(text).ok();
    let mut mac = Hmac::<Sha256>::new_from_slice(key.as_bytes()).map_err(|_| BadToken::Signature)?;
    mac.update(signed.as_bytes());
    mac.verify_slice(&decode(signature).ok_or(BadToken::Form)?).map_err(|_| BadToken::Signature)?;
    if !decode(head).and_then(|h| serde_json::from_slice::<Head>(&h).ok()).is_some_and(|h| h.alg == "HS256") { return Err(BadToken::Algorithm) }
    Claims::read(claims)?.person(now, false)
}

pub async fn save_install(tx: &mut sqlx::PgConnection, app: i32, install: Uuid, platform: Platform) -> Result<(), Refused> {
    sqlx::query("INSERT INTO install (app_id, id, platform) VALUES ($1, $2, $3) ON CONFLICT (app_id, id) DO UPDATE SET last_seen = now()")
        .bind(app).bind(install).bind(platform.name()).execute(tx).await
        .map_err(|e| if e.as_database_error().is_some_and(|d| d.is_foreign_key_violation()) { Refused::Platform } else { e.into() })?;
    Ok(())
}

/// The first link of a visitor stays. The same request again gives the same answer.
pub async fn link(pg: &PgPool, app: i32, user: &str, who: &Identify) -> Result<Link, Refused> {
    let mut tx = pg.begin().await?;
    save_install(&mut tx, app, who.install, who.platform).await?;
    // shortcut: if somebody signs in to two apps for the first time in the same instant, they stay two people. Merge them by hand when owners can.
    sqlx::query("INSERT INTO person (app_id, user_id, key) SELECT a.id, $2, coalesce((SELECT p.key FROM person p JOIN app o ON o.id = p.app_id WHERE a.shares_accounts AND o.shares_accounts AND o.dev = a.dev AND p.user_id = $2 ORDER BY p.id LIMIT 1), gen_random_uuid())
        FROM app a WHERE a.id = $1 ON CONFLICT (app_id, user_id) DO NOTHING").bind(app).bind(user).execute(&mut *tx).await?;
    let (id, person): (i64, Uuid) = sqlx::query_as("SELECT id, key FROM person WHERE app_id = $1 AND user_id = $2").bind(app).bind(user).fetch_one(&mut *tx).await?;
    sqlx::query("INSERT INTO visitor (app_id, id, install_id, person_id, linked_at) VALUES ($1, $2, $3, $4, now()) ON CONFLICT (app_id, id) DO UPDATE SET person_id = $4, linked_at = now() WHERE visitor.person_id IS NULL")
        .bind(app).bind(who.visitor).bind(who.install).bind(id).execute(&mut *tx).await?;
    let linked: Option<i64> = sqlx::query_scalar("SELECT person_id FROM visitor WHERE app_id = $1 AND id = $2").bind(app).bind(who.visitor).fetch_one(&mut *tx).await?;
    if linked != Some(id) || deletion::knows(&mut *tx, app, who.visitor).await? { return Err(Refused::Taken) }
    consent::belongs_to_person(&mut tx, app, who.install, id).await?;
    tx.commit().await?;
    Ok(Link { app, visitor: who.visitor, person })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn token(head: &str, claims: &str, key: &str) -> String {
        let signed = format!("{}.{}", URL_SAFE_NO_PAD.encode(head), URL_SAFE_NO_PAD.encode(claims));
        let mut mac = Hmac::<Sha256>::new_from_slice(key.as_bytes()).unwrap();
        mac.update(signed.as_bytes());
        format!("{signed}.{}", URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes()))
    }

    #[test]
    fn only_a_token_signed_with_the_key_names_a_person() {
        const HEAD: &str = r#"{"alg":"HS256","typ":"JWT"}"#;
        let read = |head, claims, key| user(&token(head, claims, key), "right", 1000);
        assert_eq!(read(HEAD, r#"{"sub":"user-42"}"#, "right").as_deref(), Ok("user-42"));
        assert_eq!(read(HEAD, r#"{"sub":"user-42","exp":1001}"#, "right").as_deref(), Ok("user-42"));
        for (head, claims, key, why) in [(HEAD, r#"{"sub":"user-42"}"#, "wrong", BadToken::Signature), (HEAD, r#"{"sub":"user-42","exp":1}"#, "wrong", BadToken::Signature), (r#"{"alg":"none"}"#, r#"{"sub":"user-42"}"#, "right", BadToken::Algorithm), (HEAD, r#"{"sub":"user-42","exp":1000}"#, "right", BadToken::Expired), (HEAD, r#"{"sub":"user-42","nbf":1100}"#, "right", BadToken::Early), (HEAD, r#"{"sub":" "}"#, "right", BadToken::Nobody), (HEAD, "{}", "right", BadToken::Nobody)] {
            assert_eq!(read(head, claims, key), Err(why), "{head} {claims} {key}");
        }
        for text in ["", "..", "a.b", "a.b.c"] { assert!(user(text, "right", 0).is_err(), "{text}"); }
        // Made by another program: the example of RFC 7515, A.1, has a key with raw bytes, so this one is from jwt.io.
        assert_eq!(user("eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiIxMjM0NTY3ODkwIiwibmFtZSI6IkpvaG4gRG9lIiwiaWF0IjoxNTE2MjM5MDIyfQ.SflKxwRJSMeKKF2QT4fwpMeJf36POk6yJV_adQssw5c", "your-256-bit-secret", 0).as_deref(), Ok("1234567890"));
    }
}
