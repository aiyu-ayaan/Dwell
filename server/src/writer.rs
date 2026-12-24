//! Moves batches from the queue to ClickHouse. Several writers can run at once.
use crate::{clickhouse::ClickHouse, deletion, queue::{self, LINKS, ROWS, STREAM}, settings};
use redis::{AsyncCommands, RedisResult, aio::ConnectionManager, streams::{StreamAutoClaimOptions, StreamAutoClaimReply, StreamId, StreamReadOptions, StreamReadReply}};
use sqlx::PgPool;
use std::time::{Duration, Instant};

const GROUP: &str = "writer";
const MOST: usize = 200; // batches in one insert
const ABANDONED_MS: u64 = 60_000; // longer than an insert may take

pub async fn run(pg: PgPool, ch: ClickHouse) -> anyhow::Result<()> {
    // Docker gives every copy its own HOSTNAME, and the same one after a restart.
    let name = settings::env("HOSTNAME", "local");
    let mut valkey = queue::manager()?;
    eprintln!("writer: started as {name}");
    tokio::spawn(deletion::watch(pg, ch.clone()));
    loop {
        if let Err(e) = work(&mut valkey, &ch, &name).await { eprintln!("writer: {e:#}") }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
}

/// Runs until something fails. Nothing leaves the queue before ClickHouse confirmed it.
async fn work(valkey: &mut ConnectionManager, ch: &ClickHouse, name: &str) -> anyhow::Result<()> {
    let created: RedisResult<()> = valkey.xgroup_create_mkstream(STREAM, GROUP, "0").await;
    if let Err(e) = created && e.code() != Some("BUSYGROUP") { return Err(e.into()) }

    // First what this writer took before it stopped or failed.
    loop {
        let own = read(valkey, name, "0").await?;
        if save(valkey, ch, own).await? == 0 { break }
    }
    let mut looked = None::<Instant>;
    loop {
        // Then what a writer that is gone has left behind.
        if looked.is_none_or(|t| t.elapsed() > Duration::from_secs(30)) {
            let options = StreamAutoClaimOptions::default().count(MOST);
            let left: StreamAutoClaimReply = valkey.xautoclaim_options(STREAM, GROUP, name, ABANDONED_MS, "0", options).await?;
            if save(valkey, ch, left.claimed).await? == 0 { looked = Some(Instant::now()) }
        }
        let new = read(valkey, name, ">").await?;
        let n = save(valkey, ch, new).await?;
        // ClickHouse wants few large inserts, so a short queue may grow for a second.
        if n < MOST { tokio::time::sleep(Duration::from_secs(1)).await }
    }
}

async fn read(valkey: &mut ConnectionManager, name: &str, from: &str) -> RedisResult<Vec<StreamId>> {
    let options = StreamReadOptions::default().group(GROUP, name).count(MOST);
    let reply: Option<StreamReadReply> = valkey.xread_options(&[STREAM], &[from], &options).await?;
    Ok(reply.into_iter().flat_map(|r| r.keys).flat_map(|k| k.ids).collect())
}

/// Returns the number of batches.
// shortcut: a group that ClickHouse always refuses stops the writer, set it aside if that ever happens
async fn save(valkey: &mut ConnectionManager, ch: &ClickHouse, batches: Vec<StreamId>) -> anyhow::Result<usize> {
    if batches.is_empty() { return Ok(0) }
    let lines = |of: &str| batches.iter().filter_map(|b| b.get::<String>(of)).collect::<Vec<_>>().join("\n");
    ch.insert_events(lines(ROWS)).await?;
    ch.insert_links(lines(LINKS)).await?;
    let ids: Vec<&str> = batches.iter().map(|b| b.id.as_str()).collect();
    let _: () = redis::pipe().atomic().xack(STREAM, GROUP, &ids).ignore().xdel(STREAM, &ids).ignore().query_async(valkey).await?;
    Ok(batches.len())
}
