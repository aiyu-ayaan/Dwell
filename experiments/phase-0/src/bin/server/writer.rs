//! The step between the queue and ClickHouse.
use crate::{App, STREAM};
use redis::{AsyncCommands, streams::{StreamReadOptions, StreamReadReply}};
use std::{sync::{Arc, atomic::Ordering::Relaxed}, time::Duration};

/// Moves batches to ClickHouse and removes them from the queue only after ClickHouse confirmed.
pub async fn writer(app: Arc<App>, client: redis::Client, ch: String) {
    let http = reqwest::Client::new();
    let url = format!("{ch}/?database=dwell&query=INSERT%20INTO%20events%20(project,name,ts,corrected,event_id,visitor,platform)%20FORMAT%20JSONEachRow");
    loop {
        let run = async {
            let mut c = client.get_multiplexed_async_connection_with_config(&redis::AsyncConnectionConfig::new().set_response_timeout(Some(Duration::from_secs(10)))).await?;
            let _: Result<(), _> = c.xgroup_create_mkstream(STREAM, "writer", "0").await;
            let mut from = "0"; // first the batches read before a crash, then new ones
            loop {
                let opts = StreamReadOptions::default().group("writer", "one").count(500).block(500);
                let reply: Option<StreamReadReply> = c.xread_options(&[STREAM], &[from], &opts).await?;
                app.waiting.store(c.xlen(STREAM).await?, Relaxed);
                let ids: Vec<_> = reply.into_iter().flat_map(|r| r.keys).flat_map(|k| k.ids).collect();
                if ids.is_empty() { from = ">"; continue }
                let body = ids.iter().filter_map(|i| i.get::<String>("rows")).collect::<Vec<_>>().join("\n");
                let saved = http.post(&url).body(body).timeout(Duration::from_secs(20)).send().await.is_ok_and(|r| r.status().is_success());
                if !saved { from = "0"; tokio::time::sleep(Duration::from_millis(300)).await; continue }
                let names: Vec<_> = ids.iter().map(|i| i.id.as_str()).collect();
                let _: () = redis::pipe().atomic().xack(STREAM, "writer", &names).ignore().xdel(STREAM, &names).ignore().query_async(&mut c).await?;
            }
        };
        let result: redis::RedisResult<()> = run.await;
        if let Err(e) = result { eprintln!("writer: {e}") }
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
}
