//! What the library needs from outside: time, chance and the network. Tests put others in their place.
use std::sync::Arc;
use std::time::Duration;
use ureq::{Agent, http::Uri, tls::{RootCerts, TlsConfig}};

const LARGEST_ANSWER: u64 = 1 << 20;

#[derive(Clone, Copy, Debug)]
pub struct At {
    /// The device clock, in milliseconds since 1970. It can be wrong and it can jump.
    pub ts: i64,
    /// Milliseconds on a clock that only counts forward. Its start means nothing.
    pub forward: i64,
}

impl At {
    /// On both clocks, so the age of an event stays right.
    pub fn later(self, ms: i64) -> Self { Self { ts: self.ts + ms, forward: self.forward + ms } }
}

pub trait World: Send + Sync + 'static {
    fn at(&self) -> At;
    /// From 0 up to 1.
    fn random(&self) -> f64;
    fn send(&self, request: &Request) -> Answer;
}

#[derive(Debug)]
pub struct Request { pub url: String, pub key: String, pub body: Vec<u8>, pub etag: Option<String>, pub timeout: Duration }

/// Status 0: there was no answer, and `problem` says why.
#[derive(Default, Debug)]
pub struct Answer { pub status: u16, pub retry_after: Option<String>, pub etag: Option<String>, pub body: Vec<u8>, pub problem: String }

pub struct Real { agent: Agent }

impl Real {
    pub fn new() -> Self {
        // The certificates of the system, so that the company's own ones count too.
        let tls = TlsConfig::builder().root_certs(RootCerts::PlatformVerifier).unversioned_rustls_crypto_provider(Arc::new(rustls::crypto::aws_lc_rs::default_provider())).build();
        Self { agent: Agent::config_builder().max_redirects(0).http_status_as_error(false).tls_config(tls).build().new_agent() }
    }
}

impl World for Real {
    fn at(&self) -> At { At { ts: device_clock(), forward: forward() } }

    fn random(&self) -> f64 { f64::from(uuid::Uuid::new_v4().as_u128() as u32) / (f64::from(u32::MAX) + 1.0) }

    fn send(&self, r: &Request) -> Answer {
        let mut call = self.agent.post(&r.url).header("x-app-key", &r.key).header("content-type", "application/json");
        if let Some(etag) = &r.etag { call = call.header("if-none-match", etag) }
        let mut call = call.config().timeout_global(Some(r.timeout));
        // http is allowed only to this computer, so it must not leave it through a proxy.
        if !r.url.get(..6).is_some_and(|s| s.eq_ignore_ascii_case("https:")) { call = call.proxy(None) }
        match call.build().send(&r.body[..]) {
            Ok(mut answer) => {
                let header = |name| answer.headers().get(name).and_then(|v| v.to_str().ok()).map(String::from);
                let (retry_after, etag) = (header("retry-after"), header("etag"));
                // A body that is cut off or too long counts as empty. The status still says what to do.
                let body = answer.body_mut().with_config().limit(LARGEST_ANSWER).read_to_vec().unwrap_or_default();
                Answer { status: answer.status().as_u16(), retry_after, etag, body, problem: String::new() }
            }
            Err(e) => Answer { problem: e.to_string(), ..Default::default() },
        }
    }
}

fn device_clock() -> i64 {
    let now = std::time::SystemTime::now();
    match now.duration_since(std::time::UNIX_EPOCH) { Ok(d) => d.as_millis() as i64, Err(e) => -(e.duration().as_millis() as i64) }
}

/// `Instant` stands still on Linux and macOS while a laptop sleeps. An event from before would look hours younger than it is.
#[cfg(any(target_os = "linux", target_os = "android", target_vendor = "apple"))]
fn forward() -> i64 {
    #[cfg(target_vendor = "apple")]
    const CLOCK: libc::clockid_t = libc::CLOCK_MONOTONIC;
    #[cfg(not(target_vendor = "apple"))]
    const CLOCK: libc::clockid_t = libc::CLOCK_BOOTTIME;
    let mut t = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    // SAFETY: the call only writes to `t`, which lives here.
    unsafe { libc::clock_gettime(CLOCK, &mut t) };
    #[allow(clippy::unnecessary_cast)] // 32 bits on some systems
    { t.tv_sec as i64 * 1000 + t.tv_nsec as i64 / 1_000_000 }
}
#[cfg(not(any(target_os = "linux", target_os = "android", target_vendor = "apple")))]
fn forward() -> i64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START.get_or_init(std::time::Instant::now).elapsed().as_millis() as i64
}

/// The address without a slash at the end, or why nothing can be sent to it.
pub fn address(url: &str) -> Result<String, String> {
    let url = url.trim().trim_end_matches('/');
    let uri: Uri = url.parse().map_err(|e| format!("the url is not an address: {e}"))?;
    match (uri.scheme_str(), uri.host()) {
        (Some("https"), Some(_)) | (Some("http"), Some("localhost" | "127.0.0.1" | "10.0.2.2")) => Ok(url.into()),
        _ => Err("nothing is sent: the url must start with https://, or be http:// to this computer".into()),
    }
}
