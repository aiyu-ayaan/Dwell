use super::server::{Server, answer};
use crate::world::{Answer, Real, Request, World, address};
use std::time::Duration;

fn send(text: impl Into<String>) -> (Answer, usize) {
    let text = text.into();
    let server = Server::start(move |_| text.clone());
    let a = Real::new().send(&Request { url: format!("{}/v1/config", server.url), key: "app_x".into(), body: b"{\"a\":1}".into(), etag: Some("\"old\"".into()), timeout: Duration::from_secs(5) });
    let asked = server.asked.lock().unwrap();
    assert!(asked.iter().all(|r| (r.path.as_str(), r.key.as_str(), r.etag.as_deref(), &r.body["a"]) == ("/v1/config", "app_x", Some("\"old\""), &1.into())));
    (a, asked.len())
}

#[test]
fn an_answer_keeps_its_status_whatever_the_body() {
    let (a, _) = send(answer(503, "retry-after: 5\r\netag: \"new\"\r\n", "busy"));
    assert_eq!((a.status, a.retry_after.as_deref(), a.etag.as_deref(), &a.body[..]), (503, Some("5"), Some("\"new\""), &b"busy"[..]));
    let (a, times) = send(answer(302, "location: /elsewhere\r\n", ""));
    assert_eq!((a.status, times), (302, 1), "a redirect is not followed");
    let (a, _) = send(answer(401, "", &"x".repeat((1 << 20) + 1)));
    assert_eq!((a.status, a.body.len()), (401, 0), "too long");
    let (a, _) = send("HTTP/1.1 200 X\r\ncontent-length: 50\r\n\r\n{\"values\":{}}");
    assert_eq!((a.status, a.body.len()), (200, 0), "cut off");
    let (a, _) = send("");
    assert!(a.status == 0 && !a.problem.is_empty());
}

#[test]
fn nothing_goes_to_a_strange_address() {
    for good in ["https://dwell.example.com", "https://example.com/dwell/", "http://localhost:18080", "http://127.0.0.1", "http://10.0.2.2:1"] { assert_eq!(address(good).unwrap(), good.trim_end_matches('/')); }
    for bad in ["http://dwell.example.com", "http://localhost@evil.example", "http://localhost.evil.example", "ftp://localhost", "dwell.example.com", "", "https://", "a b"] { assert!(address(bad).is_err(), "{bad}"); }
}

#[test]
fn the_clocks_run() {
    let (a, b) = (Real::new().at(), Real::new().at());
    assert!(a.ts > 1_700_000_000_000 && b.forward >= a.forward);
    assert!((0.0..1.0).contains(&Real::new().random()));
}
