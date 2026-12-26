//! Apps and their public keys.
use crate::{location::place::Detail, login::Service};
use chrono::{DateTime, Utc};
use sqlx::PgPool;
use std::{collections::{HashMap, HashSet}, sync::Arc};

/// What the intake needs to know about the app behind a key.
#[derive(Clone)]
pub struct AppInfo { pub id: i32, pub time_zone: chrono_tz::Tz, pub detail: Detail, /** Encrypted, see identity.rs. */ pub sign_in_key: Option<Vec<u8>>, /** The login service of the app. */ pub login: Option<Arc<Service>>, /** Nothing is saved that recognises a device again. */ pub anonymous: bool, pub platforms: Vec<String>, /** Some: Android has to prove that it is one of these, as "package signer". */ pub only_builds: Option<Arc<HashSet<String>>> }

/// Returns the app's ID and its public key.
pub async fn create(pg: &PgPool, name: &str, platforms: &[String], time_zone: &str) -> anyhow::Result<(i32, String)> {
    time_zone.parse::<chrono_tz::Tz>().map_err(|_| anyhow::anyhow!("unknown time zone: {time_zone}"))?;
    let mut tx = pg.begin().await?;
    let id: i32 = sqlx::query_scalar("INSERT INTO app (name, time_zone) VALUES ($1, $2) RETURNING id").bind(name).bind(time_zone).fetch_one(&mut *tx).await?;
    sqlx::query("INSERT INTO app_platform (app_id, platform) SELECT $1, unnest($2::text[])").bind(id).bind(platforms).execute(&mut *tx).await?;
    let key = add_key(&mut *tx, id).await?.expect("the app was made in this transaction");
    tx.commit().await?;
    Ok((id, key))
}

/// None: there is no such app.
pub async fn add_key(db: impl sqlx::PgExecutor<'_>, app: i32) -> sqlx::Result<Option<String>> {
    let key = format!("app_{}", uuid::Uuid::new_v4().simple());
    sqlx::query_scalar("INSERT INTO app_key (key, app_id) SELECT $1, id FROM app WHERE id = $2 RETURNING key").bind(key).bind(app).fetch_optional(db).await
}

/// Every key that is not revoked. The intake keeps them in memory, so it works while PostgreSQL is down.
pub async fn keys(pg: &PgPool) -> anyhow::Result<HashMap<String, AppInfo>> {
    type Row = (String, i32, String, String, Option<Vec<u8>>, Option<String>, Option<Vec<String>>, Option<serde_json::Value>, Option<DateTime<Utc>>, bool, Vec<String>, Option<Vec<String>>);
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT k.key, a.id, a.time_zone, a.location_detail, a.sign_in_key, l.issuer, l.audiences, l.keys, l.keys_at, a.anonymous, ARRAY(SELECT platform FROM app_platform p WHERE p.app_id = a.id), CASE WHEN a.only_listed_builds THEN ARRAY(SELECT package || ' ' || sha256 FROM android_build b WHERE b.app_id = a.id AND b.allowed_at IS NOT NULL) END FROM app_key k JOIN app a ON a.id = k.app_id LEFT JOIN app_login l ON l.app_id = a.id WHERE k.revoked_at IS NULL").fetch_all(pg).await?;
    Ok(rows.into_iter().map(|(key, id, zone, detail, sign_in_key, issuer, audiences, keys, keys_at, anonymous, platforms, builds)| {
        let only_builds = builds.map(|b| Arc::new(b.into_iter().collect()));
        let detail = match detail.as_str() { "city" => Detail::City, "region" => Detail::Region, "country" => Detail::Country, _ => Detail::Off };
        let service = || Some(Service { issuer: issuer?, audiences: audiences?, keys: serde_json::from_value(keys?).unwrap_or_default(), keys_at: keys_at?.timestamp() });
        let login = service().map(Arc::new);
        (key, AppInfo { id, time_zone: zone.parse().unwrap_or(chrono_tz::UTC), detail, sign_in_key, login, anonymous, platforms, only_builds })
    }).collect())
}
