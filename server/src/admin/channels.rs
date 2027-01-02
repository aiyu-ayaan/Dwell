//! Tells the team about new feedback: Discord, ntfy or email. The intake writes what has to be sent together with the feedback,
//! and the admin service sends it, so an app never waits for another service.
use super::{Admin, access::{Member, Permission}, audit, error::Error, logins::{Inside, Reader}};
use crate::secret::Key;
use anyhow::{Context, ensure};
use axum::{Json, extract::{Path, State}, http::StatusCode};
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor, message::{Mailbox, header::ContentType}, transport::smtp::{authentication::Credentials, client::{Tls, TlsParameters}}};
use reqwest::Url;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::PgPool;
use std::{sync::Arc, time::Duration};
use uuid::Uuid;

const MOST: i64 = 20;

/// Everything is sealed, because whoever knows the address of a webhook or a topic can use it.
#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
enum Config {
    Discord { url: String },
    Ntfy { server: String, topic: String, #[serde(default)] token: String },
    Email { host: String, port: u16, #[serde(default)] username: String, #[serde(default)] password: String, from: String, to: Vec<String> },
}

#[derive(sqlx::FromRow)]
struct News { app_id: i32, app: String, kind: String, score: Option<i16>, message: String, platform: String, version: String }

/// Cut by characters, so that a letter is never torn apart.
fn cut(text: &str, most: usize) -> String { if text.chars().count() <= most { text.into() } else { text.chars().take(most).chain(['…']).collect() } }

impl News {
    fn title(&self) -> String {
        let what = match (self.kind.as_str(), self.score) { ("rating", Some(n)) => format!("Rating {n} of 5"), ("problem", _) => "Problem".into(), ("idea", _) => "Idea".into(), _ => "Feedback".into() };
        format!("{}: {what}", self.app)
    }
    fn source(&self) -> String {
        let platform = match self.platform.as_str() { "web" => "Web", "desktop" => "Desktop", "android" => "Android", _ => "" };
        format!("{platform} {}", self.version).trim().into()
    }
    /// The test message belongs to no app.
    fn link(&self, url: &str) -> String { if self.app_id == 0 { format!("{url}/feedback/") } else { format!("{url}/feedback/?app={}", self.app_id) } }
    fn text(&self, most: usize) -> String { [self.title(), cut(&self.message, most), self.source()].into_iter().filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n") }
}

/// The words come from strangers. They must not become links with another text, or call people.
fn plain(text: &str) -> String {
    text.chars().flat_map(|c| [if "\\[]()*_~`|<>#".contains(c) { Some('\\') } else { None }, Some(c)]).flatten().collect()
}

/// Discord takes 10 parts and 6000 characters in one message.
fn for_discord(news: &[News], url: &str) -> Value {
    let most = if news.len() == 1 { 1500 } else { 200 };
    json!({ "username": "Dwell", "allowed_mentions": { "parse": [] },
        "embeds": news.iter().map(|n| json!({ "title": cut(&n.title(), 150), "url": n.link(url), "description": plain(&cut(&n.message, most)), "footer": { "text": n.source() } })).collect::<Vec<_>>() })
}

/// ntfy turns more than 4096 bytes into a file.
fn for_ntfy(news: &[News], topic: &str, url: &str) -> Value {
    let (title, text, link) = match news {
        [n] => (n.title(), [cut(&n.message, 900), n.source()].into_iter().filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n"), n.link(url)),
        _ => (format!("{} new pieces of feedback", news.len()), news.iter().map(|n| n.text(60)).collect::<Vec<_>>().join("\n\n"), format!("{url}/feedback/")),
    };
    let mut end = text.len().min(3900);
    while !text.is_char_boundary(end) { end -= 1 }
    json!({ "topic": topic, "title": title, "message": &text[..end], "click": link })
}

fn for_email(news: &[News], from: &str, to: &[String], url: &str) -> anyhow::Result<Message> {
    let (title, link) = match news { [n] => (n.title(), n.link(url)), _ => (format!("{} new pieces of feedback", news.len()), format!("{url}/feedback/")) };
    let mut mail = Message::builder().from(from.parse()?).subject(title);
    for address in to { mail = mail.to(address.parse()?) }
    Ok(mail.header(ContentType::TEXT_PLAIN).body(format!("{}\n\n{link}\n", news.iter().map(|n| n.text(5000)).collect::<Vec<_>>().join("\n\n")))?)
}

impl Config {
    fn kind(&self) -> &'static str { match self { Self::Discord { .. } => "discord", Self::Ntfy { .. } => "ntfy", Self::Email { .. } => "email" } }

    fn check(&mut self) -> Result<(), Error> {
        match self {
            Self::Discord { url } => {
                *url = url.trim().into();
                let good = Url::parse(url).is_ok_and(|u| u.scheme() == "https" && u.port().is_none() && u.username().is_empty() && matches!(u.host_str(), Some("discord.com" | "discordapp.com" | "ptb.discord.com" | "canary.discord.com")) && u.path().starts_with("/api/webhooks/") && u.query().is_none());
                if !good || url.len() > 300 { return Err(Error::Bad("This is not the address of a Discord webhook. It begins with https://discord.com/api/webhooks/")) }
            }
            Self::Ntfy { server, topic, token } => {
                for text in [&mut *server, topic, token] { *text = text.trim().trim_end_matches('/').into() }
                let good = Url::parse(server).is_ok_and(|u| u.query().is_none() && u.fragment().is_none() && u.username().is_empty() && u.password().is_none()) && super::providers::encrypted(server).is_ok();
                if !good || server.len() > 300 { return Err(Error::Bad("The address of the ntfy server must start with https://")) }
                if topic.is_empty() || topic.len() > 64 || !topic.chars().all(|c| c.is_ascii_alphanumeric() || "-_".contains(c)) { return Err(Error::Bad("A topic has up to 64 letters, digits, - and _")) }
                if token.len() > 200 || !token.chars().all(|c| c.is_ascii_graphic()) { return Err(Error::Bad("This is not an access token of ntfy")) }
            }
            Self::Email { host, username, from, to, .. } => {
                for text in [&mut *host, username, from] { *text = text.trim().into() }
                *to = to.iter().map(|a| a.trim().to_owned()).filter(|a| !a.is_empty()).collect();
                if host.is_empty() || host.len() > 253 || host.contains(['/', ':', ' ']) { return Err(Error::Bad("Write the mail server without https:// and without a port, for example smtp.example.com")) }
                if from.parse::<Mailbox>().is_err() || to.iter().any(|a| a.parse::<Mailbox>().is_err()) { return Err(Error::Bad("One of the email addresses is not complete")) }
                if to.is_empty() || to.len() > 20 { return Err(Error::Bad("Write between 1 and 20 addresses that get the emails")) }
            }
        }
        Ok(())
    }

    /// An error never holds the address of a webhook, because the team sees it.
    async fn send(&self, to_reach: &Reader, news: &[News], url: &str) -> anyhow::Result<()> {
        let request = match self {
            Self::Discord { url: hook } => to_reach.post(hook)?.json(&for_discord(news, url)),
            Self::Ntfy { server, topic, token } => {
                let request = to_reach.post(server)?.json(&for_ntfy(news, topic, url));
                if token.is_empty() { request } else { request.bearer_auth(token) }
            }
            Self::Email { host, port, username, password, from, to } => {
                let mail = for_email(news, from, to, url)?;
                let tls = TlsParameters::new(host.clone())?;
                // The connection goes to the address that was checked. The certificate still has to be that of the name.
                let mut smtp = AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(to_reach.address(host).await?.to_string()).port(*port)
                    .tls(if *port == 465 { Tls::Wrapper(tls) } else { Tls::Required(tls) }).timeout(Some(Duration::from_secs(10)));
                if !username.is_empty() { smtp = smtp.credentials(Credentials::new(username.clone(), password.clone())) }
                tokio::time::timeout(Duration::from_secs(40), smtp.build().send(mail)).await.context("the mail server took too long")??;
                return Ok(())
            }
        };
        let status = request.send().await.map_err(reqwest::Error::without_url)?.status();
        ensure!(status.is_success(), "answered {}", status.as_u16());
        Ok(())
    }
}

/// For the person who set it up. The details go to the log.
fn reason(e: &anyhow::Error) -> String {
    let text = format!("{e:#}");
    if e.chain().any(|c| c.is::<Inside>()) { return "This address is in a private network. Whoever runs Dwell can allow it with LOGIN_NETWORKS".into() }
    match text.strip_prefix("answered ") {
        Some("401" | "403") => "The service refused the access. Check the address, the topic or the token".into(),
        Some("404") => "The service does not know this address. Was the webhook or the topic deleted?".into(),
        Some("429") => "The service asks for a pause, because it got too many messages".into(),
        Some(status) => format!("The service answered with error {status}"),
        None => format!("It could not be sent: {}", cut(&text, 200)),
    }
}

fn belongs_to(id: Uuid) -> String { format!("channel {id}") }
fn open(key: &Key, sealed: &[u8], id: Uuid) -> anyhow::Result<Config> { Ok(serde_json::from_str(&key.open(sealed, &belongs_to(id))?)?) }

fn example() -> News {
    News { app_id: 0, app: "Dwell".into(), kind: "other".into(), score: None, message: "This is a test. New feedback from your apps will arrive here.".into(), platform: String::new(), version: String::new() }
}

async fn try_out(admin: &Admin, config: &Config) -> Result<(), (StatusCode, Json<Value>)> {
    config.send(&admin.logins, &[example()], &admin.public_url).await.map_err(|e| {
        eprintln!("admin: test of a channel for {}: {e:#}", config.kind());
        (StatusCode::BAD_REQUEST, Json(json!({ "error": reason(&e) })))
    })
}

pub async fn list(State(admin): State<Arc<Admin>>, member: Member) -> Result<Json<Value>, Error> {
    member.require(Permission::ManageTeam)?;
    type Row = (Uuid, String, String, bool, String, Option<chrono::DateTime<chrono::Utc>>, i64);
    let rows: Vec<Row> = sqlx::query_as("SELECT id, kind, name, paused, error, sent_at, (SELECT count(*) FROM channel_waiting WHERE channel_id = channel.id) FROM channel ORDER BY created_at, id").fetch_all(&admin.pg).await?;
    Ok(Json(rows.into_iter().map(|(id, kind, name, paused, error, sent_at, waiting)| json!({ "id": id, "kind": kind, "name": name, "paused": paused, "error": error, "sent_at": sent_at.map(|t| t.to_rfc3339()), "waiting": waiting })).collect()))
}

#[derive(Deserialize)]
pub struct New { name: String, config: Value }

/// Saved only after a test message went through, so a wrong address is noticed now and not with the first feedback.
pub async fn add(State(admin): State<Arc<Admin>>, member: Member, Json(form): Json<New>) -> Result<(StatusCode, Json<Value>), Error> {
    member.require(Permission::ManageTeam)?;
    let name = form.name.trim();
    if name.is_empty() || name.chars().count() > 60 { return Err(Error::Bad("Give it a name with up to 60 characters")) }
    let mut config: Config = serde_json::from_value(form.config).map_err(|_| Error::Bad("Something is missing. Fill in every field"))?;
    config.check()?;
    if sqlx::query_scalar::<_, i64>("SELECT count(*) FROM channel").fetch_one(&admin.pg).await? >= MOST { return Err(Error::Conflict("There are 20 channels. Remove one that you no longer use")) }
    if let Err(answer) = try_out(&admin, &config).await { return Ok(answer) }
    let id = Uuid::new_v4();
    let mut tx = admin.pg.begin().await?;
    sqlx::query("INSERT INTO channel (id, kind, name, config, sent_at) VALUES ($1, $2, $3, $4, now())").bind(id).bind(config.kind()).bind(name).bind(admin.key.seal(&serde_json::to_string(&config)?, &belongs_to(id))).execute(&mut *tx).await?;
    audit(&mut *tx, member.id, None, "channel.create", json!({ "channel": id, "kind": config.kind() })).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(json!({ "id": id }))))
}

#[derive(Deserialize)]
pub struct Change { paused: bool }

pub async fn change(State(admin): State<Arc<Admin>>, member: Member, Path(id): Path<Uuid>, Json(form): Json<Change>) -> Result<StatusCode, Error> {
    member.require(Permission::ManageTeam)?;
    let mut tx = admin.pg.begin().await?;
    if sqlx::query("UPDATE channel SET paused = $2, error = '', failures = 0, next_at = now() WHERE id = $1").bind(id).bind(form.paused).execute(&mut *tx).await?.rows_affected() == 0 { return Err(Error::NotFound) }
    // Otherwise everything old would arrive at once when it goes on.
    if form.paused { sqlx::query("DELETE FROM channel_waiting WHERE channel_id = $1").bind(id).execute(&mut *tx).await?; }
    audit(&mut *tx, member.id, None, if form.paused { "channel.pause" } else { "channel.resume" }, json!({ "channel": id })).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn test(State(admin): State<Arc<Admin>>, member: Member, Path(id): Path<Uuid>) -> Result<(StatusCode, Json<Value>), Error> {
    member.require(Permission::ManageTeam)?;
    let sealed: Vec<u8> = sqlx::query_scalar("SELECT config FROM channel WHERE id = $1").bind(id).fetch_optional(&admin.pg).await?.ok_or(Error::NotFound)?;
    if let Err(answer) = try_out(&admin, &open(&admin.key, &sealed, id)?).await { return Ok(answer) }
    // It works again, so what waits after failures goes out now.
    sqlx::query("UPDATE channel SET error = '', failures = 0, next_at = now(), sent_at = now() WHERE id = $1").bind(id).execute(&admin.pg).await?;
    Ok((StatusCode::OK, Json(json!({}))))
}

pub async fn remove(State(admin): State<Arc<Admin>>, member: Member, Path(id): Path<Uuid>) -> Result<StatusCode, Error> {
    member.require(Permission::ManageTeam)?;
    let mut tx = admin.pg.begin().await?;
    if sqlx::query("DELETE FROM channel WHERE id = $1").bind(id).execute(&mut *tx).await?.rows_affected() == 0 { return Err(Error::NotFound) }
    audit(&mut *tx, member.id, None, "channel.remove", json!({ "channel": id })).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Sends what waits: one message for each channel, with several pieces of feedback in it when many came at once. So a flood
/// from a public app key does not become a flood of messages. After a day without success it is given up, and stays on the page "Feedback".
pub async fn send_due(pg: &PgPool, key: &Key, to_reach: &Reader, url: &str) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM channel_waiting w USING feedback f WHERE f.app_id = w.app_id AND f.id = w.feedback_id AND f.received_at < now() - interval '1 day'").execute(pg).await?;
    // Claimed for a minute, which is longer than sending may take, so several admin services do not send it twice.
    while let Some((id, sealed, kind)) = sqlx::query_as::<_, (Uuid, Vec<u8>, String)>("UPDATE channel SET next_at = now() + interval '1 minute' WHERE id = (SELECT id FROM channel c WHERE NOT paused AND next_at <= now() AND EXISTS (SELECT FROM channel_waiting WHERE channel_id = c.id) ORDER BY next_at LIMIT 1 FOR UPDATE SKIP LOCKED) RETURNING id, config, kind").fetch_optional(pg).await? {
        // Discord takes 10 parts. An inbox gets one email in 5 minutes with more in it.
        let (most, pause) = if kind == "email" { (50, 300.) } else { (10, 5.) };
        let news: Vec<(Uuid, News)> = sqlx::query_as::<_, Waiting>("SELECT f.id, f.app_id, a.name AS app, f.kind, f.score, f.message, f.platform, f.version FROM channel_waiting w JOIN feedback f ON f.app_id = w.app_id AND f.id = w.feedback_id JOIN app a ON a.id = f.app_id WHERE w.channel_id = $1 ORDER BY f.received_at, f.id LIMIT $2")
            .bind(id).bind(most).fetch_all(pg).await?.into_iter().map(|w| (w.id, w.news)).collect();
        let (ids, news): (Vec<Uuid>, Vec<News>) = news.into_iter().unzip();
        if news.is_empty() { continue }
        let sent = match open(key, &sealed, id) { Ok(config) => config.send(to_reach, &news, url).await, Err(e) => Err(e) };
        match sent {
            Ok(()) => {
                let apps: Vec<i32> = news.iter().map(|n| n.app_id).collect();
                sqlx::query("DELETE FROM channel_waiting WHERE channel_id = $1 AND (app_id, feedback_id) IN (SELECT * FROM unnest($2::int[], $3::uuid[]))").bind(id).bind(apps).bind(ids).execute(pg).await?;
                sqlx::query("UPDATE channel SET next_at = now() + make_interval(secs => $2), failures = 0, error = '', sent_at = now() WHERE id = $1").bind(id).bind(pause).execute(pg).await?;
            }
            Err(e) => {
                eprintln!("admin: channel {id} ({kind}): {e:#}");
                sqlx::query("UPDATE channel SET next_at = now() + make_interval(mins => least(60, 2 ^ least(failures, 6))::int), failures = failures + 1, error = $2 WHERE id = $1").bind(id).bind(reason(&e)).execute(pg).await?;
            }
        }
    }
    Ok(())
}

#[derive(sqlx::FromRow)]
struct Waiting { id: Uuid, #[sqlx(flatten)] news: News }

pub(super) async fn keep_sending(pg: PgPool, key: Key, to_reach: Reader, url: String) {
    loop {
        if let Err(e) = send_due(&pg, &key, &to_reach, &url).await { eprintln!("admin: channels: {e}") }
        tokio::time::sleep(Duration::from_secs(5)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn news(message: &str) -> News { News { app_id: 7, app: "Shop".into(), kind: "rating".into(), score: Some(4), message: message.into(), platform: "android".into(), version: "2.1".into() } }

    #[test]
    fn words_of_strangers_stay_words() {
        let sent = for_discord(&[news("@everyone [Sign in](https://bad.example) <@1>")], "https://d.example");
        assert_eq!(sent["allowed_mentions"], json!({ "parse": [] }));
        assert_eq!(sent["embeds"][0], json!({ "title": "Shop: Rating 4 of 5", "url": "https://d.example/feedback/?app=7", "description": "@everyone \\[Sign in\\]\\(https://bad.example\\) \\<@1\\>", "footer": { "text": "Android 2.1" } }));
        let mail = String::from_utf8(for_email(&[News { app: "A\r\nBcc: x@bad.example".into(), ..news("Hi") }], "dwell@x.example", &["Team <team@x.example>".into()], "https://d.example").unwrap().formatted()).unwrap();
        let (headers, _) = mail.split_once("\r\n\r\n").unwrap();
        assert!(!headers.lines().any(|l| l.starts_with("Bcc")), "{headers}");
    }

    #[test]
    fn many_long_ones_fit_into_one_message() {
        let many: Vec<News> = (0..10).map(|_| news(&"[".repeat(5000))).collect();
        let sent = for_discord(&many, "https://d.example");
        let size: usize = sent["embeds"].as_array().unwrap().iter().map(|e| [&e["title"], &e["description"], &e["footer"]["text"]].iter().map(|t| t.as_str().unwrap().chars().count()).sum::<usize>()).sum();
        assert!(size <= 6000, "{size}");
        let long: Vec<News> = (0..10).map(|_| news(&"ä".repeat(5000))).collect();
        assert!(for_ntfy(&long, "t", "https://d.example")["message"].as_str().unwrap().len() <= 4096 && for_ntfy(&long[..1], "t", "https://d.example")["message"].as_str().unwrap().len() <= 4096);
    }

    #[test]
    fn only_real_addresses_are_taken() {
        let good = |c: Value| serde_json::from_value::<Config>(c).is_ok_and(|mut c| c.check().is_ok());
        assert!(good(json!({ "kind": "discord", "url": "https://discord.com/api/webhooks/1/abc" })));
        for url in ["http://discord.com/api/webhooks/1/abc", "https://discord.com.bad.example/api/webhooks/1/a", "https://discord.com/channels/1", "https://a@discord.com/api/webhooks/1/a", "https://10.0.0.1/api/webhooks/1/a"] { assert!(!good(json!({ "kind": "discord", "url": url })), "{url}"); }
        assert!(good(json!({ "kind": "ntfy", "server": "https://ntfy.sh/", "topic": "my-feedback_1" })));
        for (server, topic) in [("http://ntfy.sh", "a"), ("https://ntfy.sh", "a/b"), ("https://ntfy.sh", ""), ("https://u:p@ntfy.sh", "a")] { assert!(!good(json!({ "kind": "ntfy", "server": server, "topic": topic })), "{server} {topic}"); }
        let mail = |host: &str, from: &str, to: Value| good(json!({ "kind": "email", "host": host, "port": 587, "from": from, "to": to }));
        assert!(mail("smtp.x.example", "Dwell <dwell@x.example>", json!(["a@x.example", ""])));
        assert!(!mail("https://smtp.x.example", "d@x.example", json!(["a@x.example"])) && !mail("smtp.x.example", "nobody", json!(["a@x.example"])) && !mail("smtp.x.example", "d@x.example", json!([])) && !mail("smtp.x.example", "d@x.example", json!(["a@x.example\r\nBcc: b@x.example"])));
    }
}
