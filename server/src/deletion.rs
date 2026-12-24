//! Deleting people and apps. PostgreSQL deletes at once and keeps a record. ClickHouse hides the rows, once more when everything
//! that was on its way has arrived, and a nightly job removes them from disk, checks, and closes the record.
//! A record holds only hashes. For 90 days late events and links are refused with it, and after a restore it deletes again.
use crate::{clickhouse::ClickHouse, queue, secret};
use anyhow::Context;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::{DateTime, Utc};
use redis::{AsyncCommands, aio::ConnectionManager, streams::StreamRangeReply};
use serde::Deserialize;
use sqlx::{PgConnection, PgPool};
use std::{collections::{BTreeMap, HashSet}, time::Duration};
use uuid::Uuid;

const TABLES: [&str; 4] = ["events", "activity", "visits", "links"];
const AT_ONCE: usize = 2000; // a statement for ClickHouse may have 256 KB
const LOCK: i64 = 0x6477656c6c; // only one copy of the writer does this work

/// The ID of a visitor is random, so its hash leads nowhere. ClickHouse and PostgreSQL make the same one below.
pub fn mark(app: i32, visitor: Uuid) -> Vec<u8> { secret::hash(&format!("{app}:{visitor}")) }
/// The company's ID of a person can be a small number, so this hash needs the key.
pub fn mark_user(key: &secret::Key, app: i32, user: &str) -> Vec<u8> { key.digest(&format!("deleted:{app}:{user}")) }

/// Whether this visitor was deleted.
pub async fn knows(db: impl sqlx::PgExecutor<'_>, app: i32, visitor: Uuid) -> sqlx::Result<bool> {
    sqlx::query_scalar("SELECT EXISTS (SELECT FROM deletion WHERE app_id = $1 AND visitor_hashes @> ARRAY[$2])").bind(app).bind(mark(app, visitor)).fetch_one(db).await
}

/// The hash of every visitor who was deleted. The intake keeps them in memory, so it refuses them while PostgreSQL is down.
pub async fn marks(db: impl sqlx::PgExecutor<'_>) -> sqlx::Result<HashSet<Vec<u8>>> {
    Ok(sqlx::query_scalar("SELECT unnest(visitor_hashes) FROM deletion").fetch_all(db).await?.into_iter().collect())
}

/// A device that was offline may still say that a deleted person signed in. The person may come back, with a token from after the deletion.
/// The signature of `token` was checked before.
pub async fn refuses(pg: &PgPool, app: i32, user_mark: &[u8], token: &str) -> sqlx::Result<bool> {
    let at: Option<DateTime<Utc>> = sqlx::query_scalar("SELECT max(requested_at) FROM deletion WHERE app_id = $1 AND user_hash = $2").bind(app).bind(user_mark).fetch_one(pg).await?;
    Ok(at.is_some_and(|at| !made_after(token, at.timestamp())))
}

/// By `iat`. Without it a token that ends is taken as new, because it is made for one sign-in. One without any time could be from always.
fn made_after(token: &str, at: i64) -> bool {
    #[derive(Deserialize)] struct Times { iat: Option<f64>, exp: Option<f64> }
    let claims = token.split('.').nth(1).and_then(|c| URL_SAFE_NO_PAD.decode(c).ok()).and_then(|c| serde_json::from_slice::<Times>(&c).ok());
    claims.is_some_and(|t| t.iat.map_or(t.exp.is_some(), |iat| iat >= at as f64))
}

/// Deletes in PostgreSQL what belongs to these visitors and devices, and to the person with all theirs. Returns all visitors.
pub async fn erase(tx: &mut PgConnection, app: i32, person: Option<i64>, mut visitors: Vec<Uuid>, mut installs: Vec<Uuid>) -> sqlx::Result<Vec<Uuid>> {
    // The lock stops a sign-in at the same moment, which would add a visitor that is not in the list.
    sqlx::query("SELECT FROM person WHERE id = $1 FOR UPDATE").bind(person).execute(&mut *tx).await?;
    let theirs: Vec<(Uuid, Uuid)> = sqlx::query_as("SELECT id, install_id FROM visitor WHERE app_id = $1 AND (person_id = $2 OR id = ANY($3))").bind(app).bind(person).bind(&visitors).fetch_all(&mut *tx).await?;
    for (visitor, install) in theirs { if !visitors.contains(&visitor) { visitors.push(visitor) } installs.push(install) }
    sqlx::query("DELETE FROM feedback WHERE app_id = $1 AND install = ANY($2)").bind(app).bind(&installs).execute(&mut *tx).await?;
    sqlx::query("DELETE FROM consent WHERE app_id = $1 AND person_id = $2").bind(app).bind(person).execute(&mut *tx).await?;
    sqlx::query("DELETE FROM visitor WHERE app_id = $1 AND id = ANY($2)").bind(app).bind(&visitors).execute(&mut *tx).await?;
    sqlx::query("DELETE FROM person WHERE app_id = $1 AND id = $2").bind(app).bind(person).execute(&mut *tx).await?;
    // Somebody else may have signed in on the same device. What the device allows goes with it.
    sqlx::query("DELETE FROM install i WHERE app_id = $1 AND id = ANY($2) AND NOT EXISTS (SELECT FROM visitor v WHERE v.app_id = i.app_id AND v.install_id = i.id)").bind(app).bind(&installs).execute(&mut *tx).await?;
    Ok(visitors)
}

/// In the same transaction as the deletion, so that nothing is deleted without a record.
pub async fn record(tx: &mut PgConnection, app: i32, user_mark: Option<Vec<u8>>, visitors: &[Uuid]) -> sqlx::Result<i64> {
    let marks: Vec<Vec<u8>> = visitors.iter().map(|v| mark(app, *v)).collect();
    sqlx::query_scalar("INSERT INTO deletion (app_id, user_hash, visitor_hashes) VALUES ($1, $2, $3) RETURNING id").bind(app).bind(user_mark).bind(marks).fetch_one(tx).await
}

/// Everything of an app, and the app. False: there is no such app.
pub async fn erase_app(tx: &mut PgConnection, app: i32) -> sqlx::Result<bool> {
    Ok(sqlx::query("DELETE FROM app WHERE id = $1").bind(app).execute(tx).await?.rows_affected() > 0)
}
pub async fn record_app(tx: &mut PgConnection, app: i32) -> sqlx::Result<i64> {
    sqlx::query_scalar("INSERT INTO deletion (app_id, whole_app) VALUES ($1, true) RETURNING id").bind(app).fetch_one(tx).await
}

#[derive(sqlx::FromRow)]
struct Record { id: i64, app_id: i32, whole_app: bool, visitor_hashes: Vec<Vec<u8>> }
// An app that exists is never deleted here, even if a restored database gave an old number to a new app.
const RECORDS: &str = "SELECT id, app_id, whole_app AND NOT EXISTS (SELECT FROM app WHERE app.id = app_id) AS whole_app, visitor_hashes FROM deletion";

fn list(ids: &[Uuid]) -> String { ids.iter().map(|i| format!("'{i}'")).collect::<Vec<_>>().join(",") }

/// Visitors with one of these hashes who are still in a table. `on_disk`: also rows that are hidden and not removed yet.
async fn remaining(ch: &ClickHouse, app: i32, marks: &[Vec<u8>], on_disk: bool) -> anyhow::Result<Vec<Uuid>> {
    let everywhere = TABLES.map(|t| format!("SELECT DISTINCT visitor FROM {t} WHERE app = {app}")).join(" UNION ALL ");
    let mut found = vec![];
    for some in marks.chunks(AT_ONCE) {
        let some: Vec<String> = some.iter().map(|m| format!("'{}'", m.iter().map(|b| format!("{b:02X}")).collect::<String>())).collect();
        let text = ch.query(&format!("SELECT DISTINCT visitor FROM ({everywhere}) WHERE hex(SHA256(concat('{app}:', toString(visitor)))) IN ({}) SETTINGS apply_deleted_mask = {}", some.join(","), u8::from(!on_disk))).await?;
        for line in text.lines() { found.push(line.parse()?) }
    }
    Ok(found)
}

async fn app_remains(ch: &ClickHouse, app: i32, on_disk: bool) -> anyhow::Result<bool> {
    let everywhere = TABLES.map(|t| format!("SELECT app FROM {t} WHERE app = {app}")).join(" UNION ALL ");
    Ok(!ch.query(&format!("SELECT app FROM ({everywhere}) LIMIT 1 SETTINGS apply_deleted_mask = {}", u8::from(!on_disk))).await?.is_empty())
}

/// From now on no report shows them. Doing it again changes nothing.
async fn hide(ch: &ClickHouse, records: &[Record]) -> anyhow::Result<()> {
    let mut apps = BTreeMap::<i32, Vec<&Record>>::new();
    for r in records { apps.entry(r.app_id).or_default().push(r) }
    let mut which = vec![];
    for (app, records) in apps {
        if records.iter().any(|r| r.whole_app) { if app_remains(ch, app, false).await? { which.push(format!("app = {app}")) } continue }
        let marks: Vec<Vec<u8>> = records.iter().flat_map(|r| r.visitor_hashes.iter().cloned()).collect();
        let left = remaining(ch, app, &marks, false).await?;
        which.extend(left.chunks(AT_ONCE).map(|some| format!("app = {app} AND visitor IN ({})", list(some))));
    }
    for which in which { for table in TABLES { ch.query(&format!("DELETE FROM {table} WHERE {which}")).await?; } }
    ch.forget_answers().await?; // it may still show who was deleted
    Ok(())
}

/// Right after a deletion. If ClickHouse is down, or this service stops now, the writer does it from the record.
pub async fn hide_now(pg: &PgPool, ch: &ClickHouse, id: i64) {
    let work = async {
        hide(ch, &sqlx::query_as::<_, Record>(sqlx::AssertSqlSafe(format!("{RECORDS} WHERE id = $1"))).bind(id).fetch_all(pg).await?).await?;
        sqlx::query("UPDATE deletion SET hidden_at = now() WHERE id = $1").bind(id).execute(pg).await?;
        anyhow::Ok(())
    };
    if let Err(e) = work.await { eprintln!("a deletion is recorded and not finished, the writer goes on with it: {e:#}") }
}

/// Runs beside the writer. Whatever is not done is in the database, so a restart loses nothing.
pub async fn watch(pg: PgPool, ch: ClickHouse) {
    loop {
        if let Err(e) = turn(&pg, &ch).await { eprintln!("writer: deletions: {e:#}") }
        tokio::time::sleep(Duration::from_secs(30)).await;
    }
}

async fn turn(pg: &PgPool, ch: &ClickHouse) -> anyhow::Result<()> {
    // The lock belongs to this connection and ends with it, also when the program is killed.
    let mut lock = pg.acquire().await?.detach();
    if sqlx::query_scalar("SELECT pg_try_advisory_lock($1)").bind(LOCK).fetch_one(&mut lock).await? {
        follow(pg, ch, &mut queue::manager()?).await?;
        // Each day after 2:00 UTC. shortcut: that is not at night everywhere, make it a setting when somebody asks.
        let due: bool = sqlx::query_scalar("SELECT ran_at < date_trunc('day', now() - interval '2 hours', 'UTC') + interval '2 hours' FROM nightly").fetch_one(pg).await?;
        if due { night(pg, ch).await? }
    }
    sqlx::Connection::close(lock).await?;
    Ok(())
}

/// Hides again what was on its way when somebody was deleted. An intake may need 10 seconds to learn of a deletion, so a minute is added.
pub async fn follow(pg: &PgPool, ch: &ClickHouse, valkey: &mut ConnectionManager) -> anyhow::Result<()> {
    let open: Vec<(i64, DateTime<Utc>, bool)> = sqlx::query_as("SELECT id, requested_at + interval '1 minute', hidden_at IS NOT NULL FROM deletion WHERE settled_at IS NULL").fetch_all(pg).await?;
    if open.is_empty() { return Ok(()) }
    // An entry leaves the queue only when ClickHouse has it. The number of the oldest begins with its time.
    let oldest: StreamRangeReply = valkey.xrange_count(queue::STREAM, "-", "+", 1).await?;
    let until = match oldest.ids.first() { Some(first) => first.id.split('-').next().and_then(|ms| ms.parse().ok()).and_then(DateTime::from_timestamp_millis).context("the queue has an entry without a time")?, None => Utc::now() };
    let settled: Vec<i64> = open.iter().filter(|(_, from, _)| *from < until).map(|(id, ..)| *id).collect();
    let now: Vec<i64> = open.iter().filter(|(_, from, hidden)| *from < until || !hidden).map(|(id, ..)| *id).collect();
    if now.is_empty() { return Ok(()) }
    hide(ch, &sqlx::query_as::<_, Record>(sqlx::AssertSqlSafe(format!("{RECORDS} WHERE id = ANY($1)"))).bind(&now).fetch_all(pg).await?).await?;
    sqlx::query("UPDATE deletion SET hidden_at = now(), settled_at = CASE WHEN id = ANY($2) THEN now() END WHERE id = ANY($1)").bind(&now).bind(&settled).execute(pg).await?;
    Ok(())
}

/// Removes hidden rows from disk, merges months that got new events, and closes the records of which nothing remains.
pub async fn night(pg: &PgPool, ch: &ClickHouse) -> anyhow::Result<()> {
    let ch = &ch.clone().patient();
    let records: Vec<Record> = sqlx::query_as(sqlx::AssertSqlSafe(RECORDS)).fetch_all(pg).await?;
    // Also the closed ones: an intake that did not reach PostgreSQL for a while may have let something in.
    hide(ch, &records).await?;
    // Merging a part writes it again without its hidden rows. Reports need one part for each month to be fast.
    let parts = ch.query(&format!("SELECT table, partition_id FROM system.parts WHERE database = currentDatabase() AND active AND table IN ('{}') GROUP BY table, partition_id
        HAVING max(has_lightweight_delete) = 1 OR (table = 'events' AND count() > 1) ORDER BY table, partition_id", TABLES.join("','"))).await?;
    for (table, part) in parts.lines().filter_map(|l| l.split_once('\t')) {
        if let Err(e) = ch.query(&format!("OPTIMIZE TABLE {table} PARTITION ID '{part}' FINAL")).await { eprintln!("writer: {table} {part} is not merged: {e}") }
    }
    let mut left = vec![];
    let mut apps = BTreeMap::<i32, Vec<Record>>::new();
    for r in records { apps.entry(r.app_id).or_default().push(r) }
    let all: Vec<i64> = apps.values().flatten().map(|r| r.id).collect();
    for (app, records) in apps {
        let marks: Vec<Vec<u8>> = records.iter().flat_map(|r| r.visitor_hashes.iter().cloned()).collect();
        let found: HashSet<Vec<u8>> = remaining(ch, app, &marks, true).await?.into_iter().map(|v| mark(app, v)).collect();
        let whole = records.iter().any(|r| r.whole_app) && app_remains(ch, app, true).await?;
        left.extend(records.iter().filter(|r| (r.whole_app && whole) || r.visitor_hashes.iter().any(|m| found.contains(m))).map(|r| r.id));
    }
    if !left.is_empty() { eprintln!("writer: {} deletions are not finished, the next night tries again", left.len()) }
    sqlx::query("UPDATE deletion SET finished_at = CASE WHEN id = ANY($2) THEN NULL ELSE coalesce(finished_at, now()) END WHERE id = ANY($1) AND settled_at IS NOT NULL").bind(&all).bind(&left).execute(pg).await?;
    // Nothing older than 90 days is taken in any more, see check.rs.
    sqlx::query("DELETE FROM deletion WHERE finished_at IS NOT NULL AND requested_at < now() - interval '90 days'").execute(pg).await?;
    sqlx::query("UPDATE nightly SET ran_at = now()").execute(pg).await?;
    Ok(())
}

/// One line of JSON for each record that is kept. They belong into every backup, or better beside it.
pub async fn lines(pg: &PgPool) -> sqlx::Result<Vec<String>> {
    sqlx::query_scalar("SELECT json_build_object('app', app_id, 'whole_app', whole_app, 'user_hash', encode(user_hash, 'hex'), 'visitor_hashes', ARRAY(SELECT encode(h, 'hex') FROM unnest(visitor_hashes) h), 'requested_at', requested_at)::text FROM deletion ORDER BY id").fetch_all(pg).await
}

/// After a restore: deletes again what the backup brought back. Safe to repeat.
pub async fn apply(pg: &PgPool, ch: &ClickHouse, line: &str) -> anyhow::Result<()> {
    serde_json::from_str::<serde_json::Value>(line).context("this is not a line of \"deletions list\"")?;
    let mut tx = pg.begin().await?;
    const READ: &str = "WITH l AS (SELECT $1::json AS l), r AS (SELECT (l->>'app')::int AS app, (l->>'whole_app')::boolean AS whole, decode(l->>'user_hash', 'hex') AS user_hash, ARRAY(SELECT decode(h, 'hex') FROM json_array_elements_text(l->'visitor_hashes') h) AS marks, (l->>'requested_at')::timestamptz AS at FROM l)";
    let known: Option<i64> = sqlx::query_scalar(sqlx::AssertSqlSafe(format!("{READ} UPDATE deletion d SET hidden_at = NULL, settled_at = NULL, finished_at = NULL, due_at = now() + interval '2 days' FROM r WHERE d.app_id = r.app AND d.whole_app = r.whole AND d.user_hash IS NOT DISTINCT FROM r.user_hash AND d.visitor_hashes = r.marks AND d.requested_at = r.at RETURNING d.id"))).bind(line).fetch_optional(&mut *tx).await?;
    let id = match known {
        Some(id) => id,
        None => sqlx::query_scalar(sqlx::AssertSqlSafe(format!("{READ} INSERT INTO deletion (app_id, whole_app, user_hash, visitor_hashes, requested_at) SELECT app, whole, user_hash, marks, at FROM r RETURNING id"))).bind(line).fetch_one(&mut *tx).await?,
    };
    let (app, whole, marks): (i32, bool, Vec<Vec<u8>>) = sqlx::query_as("SELECT app_id, whole_app, visitor_hashes FROM deletion WHERE id = $1").bind(id).fetch_one(&mut *tx).await?;
    if whole {
        erase_app(&mut tx, app).await?;
        // The restored database does not know that this number was used. A new app must not get it.
        sqlx::query("SELECT setval('app_id_seq', greatest($1, (SELECT last_value FROM app_id_seq)))").bind(i64::from(app)).execute(&mut *tx).await?;
    } else {
        let visitors = remaining(ch, app, &marks, false).await?;
        let installs = match &visitors[..] { [] => vec![], some => installs(ch, app, some).await? };
        let people: Vec<i64> = sqlx::query_scalar("SELECT DISTINCT person_id FROM visitor WHERE app_id = $1 AND person_id IS NOT NULL AND sha256(convert_to(app_id || ':' || id, 'UTF8')) = ANY($2)").bind(app).bind(&marks).fetch_all(&mut *tx).await?;
        for person in people { erase(&mut tx, app, Some(person), vec![], vec![]).await?; }
        erase(&mut tx, app, None, visitors, installs).await?;
    }
    tx.commit().await?;
    hide_now(pg, ch, id).await;
    Ok(())
}

/// The devices from which these visitors sent events.
pub async fn installs(ch: &ClickHouse, app: i32, visitors: &[Uuid]) -> anyhow::Result<Vec<Uuid>> {
    let mut all = vec![];
    for some in visitors.chunks(AT_ONCE) { for line in ch.query(&format!("SELECT DISTINCT install FROM events WHERE app = {app} AND visitor IN ({})", list(some))).await?.lines() { all.push(line.parse()?) } }
    Ok(all)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_deleted_person_comes_back_only_with_a_new_token() {
        let token = |claims: &str| format!("e30.{}.x", URL_SAFE_NO_PAD.encode(claims));
        for (claims, good) in [(r#"{"iat":1001}"#, true), (r#"{"iat":999,"exp":9999}"#, false), (r#"{"exp":9999}"#, true), ("{}", false), ("no", false)] { assert_eq!(made_after(&token(claims), 1000), good, "{claims}"); }
    }

    #[test]
    fn hashes_depend_on_the_app_and_that_of_a_user_on_the_key() {
        let key = |b: u8| secret::Key::new(&base64::engine::general_purpose::STANDARD.encode([b; 32])).unwrap();
        assert_ne!(mark(1, Uuid::nil()), mark(2, Uuid::nil()));
        assert_ne!(mark_user(&key(1), 1, "42"), mark_user(&key(2), 1, "42"));
        assert_eq!(mark_user(&key(1), 1, "42"), mark_user(&key(1), 1, "42"));
    }
}
