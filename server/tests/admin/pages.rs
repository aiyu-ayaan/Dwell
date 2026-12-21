//! Which pages of the admin app open without a session. The files are in tests/admin/files.
use crate::setup::Server;
use reqwest::Method;
use serde_json::Value;

#[tokio::test]
async fn no_page_opens_without_a_session() {
    let s = Server::start().await;
    s.owner().await;
    let mut stranger = s.browser();
    for path in ["/", "/index.html", "/reports", "/reports/", "/reports/index.html", "/unknown", "//reports/", "/sign-in/../reports/", "/sign-in/%2e%2e/reports/", "/sign-in/%2e%2e%2freports/", "/_astro/../reports/index.html", "/_astro/%2e%2e/reports/index.html", "/_astro/..%2freports%2findex.html"] {
        let response = stranger.send(Method::GET, path, Value::Null).await;
        let (status, target) = (response.status().as_u16(), response.headers().get("location").cloned());
        assert_eq!((status, target.unwrap().as_bytes()), (303, &b"/sign-in/"[..]), "{path}");
        assert!(!response.text().await.unwrap().contains("page"), "{path}");
    }
    stranger.cookies.push(("__Host-dwell".into(), "invented".into()));
    assert_eq!(stranger.status(Method::GET, "/", Value::Null).await, 303, "an invented session");

    let mut owner = s.owner().await;
    let page = owner.send(Method::GET, "/reports/", Value::Null).await;
    assert_eq!((page.headers()["cache-control"].to_str().unwrap(), page.headers()["x-frame-options"].to_str().unwrap()), ("no-store", "DENY"));
    assert_eq!(page.text().await.unwrap(), "reports page\n");
    let mut left = owner.clone();
    assert_eq!(owner.status(Method::POST, "/api/sign-out", Value::Null).await, 204);
    assert_eq!(left.status(Method::GET, "/reports/", Value::Null).await, 303, "the old cookie after signing out");
    s.stop().await;
}

#[tokio::test]
async fn the_way_in_is_open() {
    let s = Server::start().await;
    s.owner().await;
    let mut stranger = s.browser();
    for (path, text) in [("/sign-in/", "sign-in page\n"), ("/sign-in/?error=try-again", "sign-in page\n"), ("/invite/", "invite page\n"), ("/_astro/a.css", "body {}\n")] {
        let response = stranger.send(Method::GET, path, Value::Null).await;
        assert_eq!((response.status().as_u16(), response.text().await.unwrap().as_str()), (200, text), "{path}");
    }
    // The way back from a login service and the invite links have no slash at the end.
    assert_eq!(stranger.send(Method::GET, "/sign-in?error=try-again", Value::Null).await.headers()["location"], "/sign-in/?error=try-again");
    let unknown = stranger.send(Method::GET, "/api/unknown", Value::Null).await;
    assert_eq!((unknown.status().as_u16(), unknown.json::<Value>().await.unwrap()["error"].as_str()), (404, Some("Not found")));
    s.stop().await;
}
