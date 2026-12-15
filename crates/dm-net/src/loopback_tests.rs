//! End-to-end tests of `NetClient` against the loopback server in `testing.rs`. Compiled
//! only with `cfg(test)`; see "Tests" on [`crate::NetClient`] for why this does not weaken
//! the production HTTPS rule.

use std::time::{Duration, Instant};

use dm_core::{error::BlockReason, ipc::HostPurpose};
use url::Url;

use crate::{
    AllowList, HostLimits, NetClient, NetConfig, NetError, Request, RetryPolicy, Validators,
    testing::{Reply, Seen, TestServer},
};

const CATALOG: &str = "www.catalog.update.microsoft.com";
const SECOND: &str = "second.example.com";
const FILES: &str = "files.example.com";

fn allow() -> AllowList {
    AllowList::new([
        (CATALOG, HostPurpose::Metadata),
        (SECOND, HostPurpose::Metadata),
        (FILES, HostPurpose::Download),
    ])
    .unwrap()
}

fn config() -> NetConfig {
    NetConfig {
        label: "test",
        retry: RetryPolicy {
            max_attempts: 3,
            base_delay: Duration::from_millis(10),
            max_delay: Duration::from_millis(40),
            max_retry_after: Duration::from_secs(2),
        },
        default_limits: HostLimits::new(8, Duration::ZERO, Duration::ZERO),
        request_timeout: Duration::from_secs(10),
        ..NetConfig::default()
    }
}

fn client(server: &TestServer) -> NetClient {
    client_with(server, config())
}

fn client_with(server: &TestServer, config: NetConfig) -> NetClient {
    NetClient::loopback_for_tests(allow(), config, server.port).unwrap()
}

fn url(server: &TestServer, host: &str, path: &str) -> Url {
    Url::parse(&format!("http://{host}:{}{path}", server.port)).unwrap()
}

#[tokio::test]
async fn get_returns_status_body_headers_and_sends_the_user_agent() {
    let server = TestServer::start(|_, _| {
        Reply::ok("<html>ok</html>")
            .header("Content-Type", "text/html; charset=utf-8")
            .header("ETag", "\"v1\"")
            .header("Last-Modified", "Wed, 21 Oct 2015 07:28:00 GMT")
    })
    .await;
    let response = client(&server)
        .send(
            Request::get(url(&server, CATALOG, "/Search.aspx?q=PCI%5CVEN_10EC"))
                .accept("text/html"),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    assert!(response.is_success());
    assert_eq!(response.text().unwrap(), "<html>ok</html>");
    assert_eq!(response.content_type(), Some("text/html; charset=utf-8"));
    assert_eq!(response.validators().etag.as_deref(), Some("\"v1\""));
    assert_eq!(response.attempts(), 1);

    let seen = &server.seen()[0];
    assert_eq!(seen.method, "GET");
    assert_eq!(seen.target, "/Search.aspx?q=PCI%5CVEN_10EC");
    assert_eq!(seen.header("user-agent"), Some(crate::USER_AGENT));
    assert_eq!(seen.header("accept"), Some("text/html"));
    assert!(seen.header("host").unwrap().starts_with(CATALOG));
    assert_eq!(seen.header("cookie"), None);
    assert_eq!(seen.header("referer"), None);
}

#[tokio::test]
async fn hosts_off_the_list_are_never_contacted() {
    let server = TestServer::start(|_, _| Reply::ok("x")).await;
    let c = client(&server);
    let err = c
        .send(Request::get(url(&server, "evil.example.org", "/")))
        .await
        .unwrap_err();
    assert_eq!(err.block_reason(), Some(BlockReason::HostNotAllowed));
    // A metadata request to a download-only host is refused too.
    let err = c
        .send(Request::get(url(&server, FILES, "/a.cab")))
        .await
        .unwrap_err();
    assert_eq!(err.block_reason(), Some(BlockReason::HostNotAllowed));
    assert_eq!(server.count(), 0);
    // Wrong port: still blocked before connecting.
    let wrong_port = Url::parse(&format!(
        "http://{CATALOG}:{}/",
        server.port.wrapping_add(1)
    ))
    .unwrap();
    assert!(c.send(Request::get(wrong_port)).await.is_err());
    assert_eq!(server.count(), 0);
}

#[tokio::test]
async fn size_cap_applies_with_and_without_content_length() {
    let server = TestServer::start(|seen, _| {
        let reply = Reply::ok(vec![b'a'; 100]);
        if seen.target == "/chunked" {
            reply.without_length()
        } else {
            reply
        }
    })
    .await;
    let c = client(&server);
    for path in ["/declared", "/chunked"] {
        let err = c
            .send(Request::get(url(&server, CATALOG, path)).max_bytes(10))
            .await
            .unwrap_err();
        assert!(
            matches!(err, NetError::TooLarge { limit: 10, .. }),
            "{path}: {err}"
        );
    }
    // At the cap exactly is fine.
    let ok = c
        .send(Request::get(url(&server, CATALOG, "/chunked")).max_bytes(100))
        .await
        .unwrap();
    assert_eq!(ok.body().len(), 100);
    // The size cap is not retried.
    assert_eq!(server.count(), 3);
}

/// The port the client connected to, from the `Host` header.
fn port_of(seen: &Seen) -> u16 {
    seen.header("host")
        .and_then(|h| h.rsplit_once(':'))
        .and_then(|(_, p)| p.parse().ok())
        .unwrap()
}

#[tokio::test]
async fn redirects_to_allowed_hosts_are_followed() {
    let server = TestServer::start(|seen, _| match seen.target.as_str() {
        "/start" => Reply::status(302).header(
            "Location",
            &format!("http://{SECOND}:{}/next?x=1", port_of(seen)),
        ),
        "/next?x=1" => Reply::status(301).header("Location", "/final"),
        _ => Reply::ok("done"),
    })
    .await;
    let response = client(&server)
        .send(Request::get(url(&server, CATALOG, "/start")))
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    assert_eq!(response.text().unwrap(), "done");
    assert_eq!(response.url().host_str(), Some(SECOND));
    assert_eq!(response.url().path(), "/final");
    let seen = server.seen();
    assert_eq!(seen.len(), 3);
    assert!(seen[1].header("host").unwrap().starts_with(SECOND));
}

#[tokio::test]
async fn redirects_off_the_list_are_refused() {
    let server = TestServer::start(|seen, _| {
        let port = port_of(seen);
        let to = |location: String| Reply::status(302).header("Location", &location);
        match seen.target.as_str() {
            "/evil" => to(format!("http://evil.example.org:{port}/x")),
            // On the list, but for downloads only.
            "/download-host" => to(format!("http://{FILES}:{port}/a.cab")),
            // On the list, another port.
            "/other-port" => to(format!("http://{SECOND}:{}/", port.wrapping_add(1))),
            _ => Reply::ok("should not be reached"),
        }
    })
    .await;
    let c = client(&server);
    for path in ["/evil", "/download-host", "/other-port"] {
        let err = c
            .send(Request::get(url(&server, CATALOG, path)))
            .await
            .unwrap_err();
        assert_eq!(
            err.block_reason(),
            Some(BlockReason::RedirectNotAllowed),
            "{path}"
        );
    }
    assert_eq!(server.count(), 3);
}

#[tokio::test]
async fn redirect_loops_stop_at_the_hop_limit() {
    let server = TestServer::start(|_, _| Reply::status(302).header("Location", "/loop")).await;
    let err = client(&server)
        .send(Request::get(url(&server, CATALOG, "/loop")))
        .await
        .unwrap_err();
    assert!(matches!(err, NetError::TooManyRedirects { .. }), "{err}");
    assert_eq!(server.count(), 6);
}

#[tokio::test]
async fn manual_mode_returns_the_redirect_and_its_location() {
    let server = TestServer::start(|_, _| {
        Reply::status(302).header("Location", "/ErrorInline.aspx?id=2380070948")
    })
    .await;
    let form = [(
        "updateIDs",
        r#"[{"size":0,"updateID":"55e4c288-1590-4fed-b4c1-248ebd64da45","uidInfo":"55e4c288-1590-4fed-b4c1-248ebd64da45"}]"#,
    )];
    let response = client(&server)
        .send(
            Request::post_form(url(&server, CATALOG, "/DownloadDialog.aspx"), form).no_redirects(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), 302);
    assert!(response.is_redirect());
    assert_eq!(response.location(), Some("/ErrorInline.aspx?id=2380070948"));
    assert_eq!(response.location_url().unwrap().path(), "/ErrorInline.aspx");
    assert_eq!(server.count(), 1);

    let seen = &server.seen()[0];
    assert_eq!(seen.method, "POST");
    assert_eq!(
        seen.header("content-type"),
        Some("application/x-www-form-urlencoded")
    );
    let decoded: Vec<(String, String)> = url::form_urlencoded::parse(&seen.body)
        .into_owned()
        .collect();
    assert_eq!(decoded, vec![(form[0].0.to_owned(), form[0].1.to_owned())]);
}

#[tokio::test]
async fn post_then_303_becomes_get_and_307_keeps_the_body() {
    let server = TestServer::start(|seen, _| match seen.target.as_str() {
        "/see-other" => Reply::status(303).header("Location", "/result"),
        "/temporary" => Reply::status(307).header("Location", "/result"),
        _ => Reply::ok("r"),
    })
    .await;
    let c = client(&server);
    c.send(Request::post_form(
        url(&server, CATALOG, "/see-other"),
        [("a", "1")],
    ))
    .await
    .unwrap();
    c.send(Request::post_form(
        url(&server, CATALOG, "/temporary"),
        [("a", "1")],
    ))
    .await
    .unwrap();
    let seen = server.seen();
    assert_eq!(
        (seen[1].method.as_str(), seen[1].body.as_slice()),
        ("GET", b"".as_slice())
    );
    assert_eq!(
        (seen[3].method.as_str(), seen[3].body.as_slice()),
        ("POST", b"a=1".as_slice())
    );
}

#[tokio::test]
async fn retryable_statuses_are_retried_then_succeed() {
    let server = TestServer::start(|_, i| match i {
        0 => Reply::status(503),
        1 => Reply::status(429).header("Retry-After", "0"),
        _ => Reply::ok("fine"),
    })
    .await;
    let response = client(&server)
        .send(Request::get(url(&server, CATALOG, "/")))
        .await
        .unwrap();
    assert_eq!(response.text().unwrap(), "fine");
    assert_eq!(response.attempts(), 3);
    assert_eq!(server.count(), 3);
}

#[tokio::test]
async fn retries_are_bounded() {
    let server = TestServer::start(|_, _| Reply::status(500)).await;
    let err = client(&server)
        .send(Request::get(url(&server, CATALOG, "/")))
        .await
        .unwrap_err();
    assert!(
        matches!(
            err,
            NetError::Unavailable {
                status: 500,
                attempts: 3,
                ..
            }
        ),
        "{err}"
    );
    assert!(err.is_retriable());
    assert_eq!(server.count(), 3);
}

#[tokio::test]
async fn retry_after_is_honoured_and_capped() {
    let server = TestServer::start(|_, i| match i {
        0 => Reply::status(503).header("Retry-After", "1"),
        _ => Reply::ok("ok"),
    })
    .await;
    let started = Instant::now();
    client(&server)
        .send(Request::get(url(&server, CATALOG, "/")))
        .await
        .unwrap();
    assert!(started.elapsed() >= Duration::from_secs(1));

    let server = TestServer::start(|_, _| Reply::status(429).header("Retry-After", "3600")).await;
    let started = Instant::now();
    let err = client(&server)
        .send(Request::get(url(&server, CATALOG, "/")))
        .await
        .unwrap_err();
    assert!(matches!(err, NetError::RetryAfterTooLong { .. }), "{err}");
    assert!(started.elapsed() < Duration::from_secs(2));
    assert_eq!(server.count(), 1);
}

#[tokio::test]
async fn a_retry_check_retries_flagged_error_pages() {
    let server = TestServer::start(|_, i| match i {
        0 => Reply::ok("<div id=\"errorPageDisplayedError\">8DDD0010</div>"),
        _ => Reply::ok("<table id=\"ctl00_catalogBody_updateMatches\"></table>"),
    })
    .await;
    let response = client(&server)
        .send(
            Request::get(url(&server, CATALOG, "/Search.aspx?q=x"))
                .retry_when(|r| r.text().is_ok_and(|t| t.contains("8DDD0010"))),
        )
        .await
        .unwrap();
    assert!(response.text().unwrap().contains("updateMatches"));
    assert_eq!(response.attempts(), 2);

    let server = TestServer::start(|_, _| Reply::ok("8DDD0010")).await;
    let err = client(&server)
        .send(Request::get(url(&server, CATALOG, "/")).retry_when(|r| r.body() == b"8DDD0010"))
        .await
        .unwrap_err();
    assert!(
        matches!(
            err,
            NetError::Unavailable {
                status: 200,
                attempts: 3,
                ..
            }
        ),
        "{err}"
    );
}

#[tokio::test]
async fn dropped_connections_are_retried() {
    let server = TestServer::start(|_, i| {
        if i == 0 {
            Reply::hang_up()
        } else {
            Reply::ok("back")
        }
    })
    .await;
    let response = client(&server)
        .send(Request::get(url(&server, CATALOG, "/")))
        .await
        .unwrap();
    assert_eq!(response.text().unwrap(), "back");
    assert_eq!(response.attempts(), 2);

    let server = TestServer::start(|_, _| Reply::hang_up()).await;
    let err = client(&server)
        .send(Request::get(url(&server, CATALOG, "/Search.aspx?q=SECRET")))
        .await
        .unwrap_err();
    assert!(
        matches!(err, NetError::Network { attempts: 3, .. }),
        "{err}"
    );
    assert!(!err.to_string().contains("SECRET"), "{err}");
}

#[tokio::test]
async fn conditional_get_sends_validators_and_reports_not_modified() {
    let server = TestServer::start(|seen, _| {
        if seen.header("if-none-match") == Some("\"v1\"") {
            Reply::status(304).header("ETag", "\"v1\"")
        } else {
            Reply::ok("fresh").header("ETag", "\"v1\"")
        }
    })
    .await;
    let c = client(&server);
    let first = c
        .send(Request::get(url(&server, CATALOG, "/feed.xml")))
        .await
        .unwrap();
    assert!(!first.is_not_modified());
    let validators = Validators {
        last_modified: Some("Wed, 21 Oct 2015 07:28:00 GMT".into()),
        ..first.validators().clone()
    };
    let second = c
        .send(Request::get(url(&server, CATALOG, "/feed.xml")).conditional(validators))
        .await
        .unwrap();
    assert!(second.is_not_modified());
    assert!(second.body().is_empty());
    let seen = server.seen();
    assert_eq!(seen[0].header("if-none-match"), None);
    assert_eq!(
        seen[1].header("if-modified-since"),
        Some("Wed, 21 Oct 2015 07:28:00 GMT")
    );
}

#[tokio::test]
async fn cancellation_ends_a_request_promptly() {
    let server = TestServer::start(|_, _| Reply::ok("late").delay(Duration::from_secs(5))).await;
    let started = Instant::now();
    let err = client(&server)
        .send_cancellable(
            Request::get(url(&server, CATALOG, "/slow")),
            tokio::time::sleep(Duration::from_millis(100)),
        )
        .await
        .unwrap_err();
    assert!(matches!(err, NetError::Cancelled));
    assert!(started.elapsed() < Duration::from_secs(2));

    // A per-attempt timeout is a network failure and is retried, then reported.
    let started = Instant::now();
    let err = client_with(
        &server,
        NetConfig {
            retry: RetryPolicy {
                max_attempts: 1,
                ..config().retry
            },
            ..config()
        },
    )
    .send(Request::get(url(&server, CATALOG, "/slow")).timeout(Duration::from_millis(150)))
    .await
    .unwrap_err();
    assert!(
        matches!(err, NetError::Network { attempts: 1, .. }),
        "{err}"
    );
    assert!(started.elapsed() < Duration::from_secs(2));
}

#[tokio::test]
async fn per_host_concurrency_and_spacing_are_enforced() {
    let server = TestServer::start(|_, _| Reply::ok("x").delay(Duration::from_millis(60))).await;
    let c = client_with(
        &server,
        config().with_host_limits(
            CATALOG,
            HostLimits::new(1, Duration::from_millis(150), Duration::ZERO),
        ),
    );
    // Warm up first: the very first exchange of a client is slower to connect, which
    // would shorten the gap the server measures to the next arrival.
    c.send(Request::get(url(&server, CATALOG, "/0")))
        .await
        .unwrap();
    let (a, b, d) = tokio::join!(
        c.send(Request::get(url(&server, CATALOG, "/1"))),
        c.send(Request::get(url(&server, CATALOG, "/2"))),
        c.send(Request::get(url(&server, CATALOG, "/3"))),
    );
    a.unwrap();
    b.unwrap();
    d.unwrap();
    assert_eq!(server.max_in_flight(), 1);
    let mut times: Vec<Instant> = server.seen().iter().map(|s| s.at).collect();
    times.sort();
    for pair in times.windows(2) {
        // Spacing is between client-side starts; allow for loopback connect jitter.
        assert!(
            pair[1].duration_since(pair[0]) >= Duration::from_millis(120),
            "starts {:?} apart",
            pair[1].duration_since(pair[0])
        );
    }

    // Another host has its own (default) limits and runs in parallel.
    let started = Instant::now();
    let (a, b) = tokio::join!(
        c.send(Request::get(url(&server, SECOND, "/1"))),
        c.send(Request::get(url(&server, SECOND, "/2"))),
    );
    a.unwrap();
    b.unwrap();
    assert!(started.elapsed() < Duration::from_millis(500));
}
