//! What people allow. Before sign-in a choice belongs to the device. After it, a no on any device counts for the person everywhere,
//! and a yes counts only on the device where it was said.
use crate::identity::{self, Refused};
use chrono::{DateTime, TimeDelta, Utc};
use dwell_contract::{Consent, Purpose};
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

/// Sending it again changes nothing, and an older choice never replaces a newer one. Returns what is refused here now.
pub async fn save(pg: &PgPool, app: i32, said: &Consent, now: DateTime<Utc>) -> Result<Vec<Purpose>, Refused> {
    let mut tx = pg.begin().await?;
    identity::save_install(&mut tx, app, said.install, said.platform).await?;
    let person: Option<i64> = sqlx::query_scalar("SELECT person_id FROM visitor WHERE app_id = $1 AND id = $2 AND install_id = $3").bind(app).bind(said.visitor).bind(said.install).fetch_optional(&mut *tx).await?.flatten();
    for c in &said.choices {
        // As with events: how long ago it was is right even when the clock is wrong. That needs a moment more or less on each try,
        // so while the clock was not changed, the device's own time decides which choice is newer.
        let at = (now - TimeDelta::milliseconds(said.sent_at - c.at)).min(now);
        sqlx::query("INSERT INTO consent (app_id, install_id, purpose, agreed, changed_at, device_at, person_id) VALUES ($1, $2, $3, $4, $5, $6, $7)
            ON CONFLICT (app_id, install_id, purpose) DO UPDATE SET agreed = EXCLUDED.agreed, changed_at = EXCLUDED.changed_at, device_at = EXCLUDED.device_at, person_id = EXCLUDED.person_id
            WHERE CASE WHEN abs(extract(epoch FROM (EXCLUDED.changed_at - EXCLUDED.device_at) - (consent.changed_at - consent.device_at))) < 60 THEN EXCLUDED.device_at >= consent.device_at ELSE EXCLUDED.changed_at > consent.changed_at END")
            .bind(app).bind(said.install).bind(c.purpose.name()).bind(c.agreed).bind(at).bind(DateTime::from_timestamp_millis(c.at)).bind(person).execute(&mut *tx).await?;
        if let Some(person) = person && !c.agreed {
            sqlx::query("INSERT INTO refusal VALUES ($1, $2, $3, $4) ON CONFLICT (app_id, person_id, purpose) DO UPDATE SET refused_at = greatest(refusal.refused_at, EXCLUDED.refused_at)")
                .bind(app).bind(person).bind(c.purpose.name()).bind(at).execute(&mut *tx).await?;
        }
    }
    let refused = refused(&mut *tx, app, said.install, said.visitor).await?;
    tx.commit().await?;
    Ok(refused)
}

/// What is refused on this device: here, or by the person on another one.
pub async fn refused(db: impl sqlx::PgExecutor<'_>, app: i32, install: Uuid, visitor: Option<Uuid>) -> sqlx::Result<Vec<Purpose>> {
    let names: Vec<String> = sqlx::query_scalar("SELECT purpose FROM consent WHERE app_id = $1 AND install_id = $2 AND NOT agreed UNION SELECT purpose FROM refused_visitor WHERE app_id = $1 AND visitor = $3 ORDER BY 1")
        .bind(app).bind(install).bind(visitor).fetch_all(db).await?;
    Ok([Purpose::Analytics, Purpose::Promotions].into_iter().filter(|p| names.iter().any(|n| n == p.name())).collect())
}

/// Somebody signs in on a device that said no before. From now on it is their no. The next person here does not get it.
pub async fn belongs_to_person(tx: &mut PgConnection, app: i32, install: Uuid, person: i64) -> sqlx::Result<()> {
    sqlx::query("WITH said AS (UPDATE consent SET person_id = $3 WHERE app_id = $1 AND install_id = $2 AND NOT agreed AND person_id IS NULL RETURNING purpose, changed_at)
        INSERT INTO refusal SELECT $1, $3, purpose, changed_at FROM said ON CONFLICT (app_id, person_id, purpose) DO UPDATE SET refused_at = greatest(refusal.refused_at, EXCLUDED.refused_at)")
        .bind(app).bind(install).bind(person).execute(tx).await.map(drop)
}

/// Visitors whose person said no to analytics on another device.
pub async fn refused_visitors(db: impl sqlx::PgExecutor<'_>) -> sqlx::Result<std::collections::HashSet<(i32, Uuid)>> {
    Ok(sqlx::query_as::<_, (i32, Uuid)>("SELECT app_id, visitor FROM refused_visitor WHERE purpose = 'analytics'").fetch_all(db).await?.into_iter().collect())
}
