//! Tests of `NetClient::send_stream` against the loopback server in `testing.rs`.

use std::time::{Duration, Instant};

use dm_core::{error::BlockReason, ipc::HostPurpose};
use tokio::sync::watch;
use url::Url;

use crate::{
    AllowList, HostLimits, NetClient, NetConfig, NetError, Request, RetryPolicy, SecretValue,
    testing::{Reply, TestServer},
};

const API: &str = "api.anthropic.com";
const OTHER: &str = "www.catalog.update.microsoft.com";

fn client(server: &TestServer) -> NetClient {
    let allow = AllowList::new([
        (API, HostPurpose::Assistant),
        (OTHER, HostPurpose::Metadata),
    ])
    .unwrap();
    let config = NetConfig {
        label: "assistant-test",
        retry: RetryPolicy {
            max_attempts: 3,
            base_delay: Duration::from_millis(10),
            max_delay: Duration::from_millis(40),
            max_retry_after: Duration::from_secs(2),
        },
        default_limits: HostLimits::new(4, Duration::ZERO, Duration::ZERO),
        ..NetConfig::default()
    };
    NetClient::loopback_for_tests(allow, config, server.port).unwrap()
}

fn request(server: &TestServer, host: &str) -> Request {
    let url = Url::parse(&format!("http://{host}:{}/v1/messages", server.port)).unwrap();
    Request::post_json(url, br#"{"stream":true}"#.to_vec())
        .purpose(HostPurpose::Assistant)
        .header("anthropic-version", "2026-10-21")
        .secret_header("x-api-key", SecretValue::new("sk-ant-test-KEY"))
}

fn never() -> watch::Receiver<bool> {
    // A dropped sender whose last value is `false` never cancels.
    let (_, rx) = watch::channel(false);
    rx
}

async fn read_all(response: &mut crate::StreamResponse) -> Result<Vec<u8>, NetError> {
    let mut out = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        out.extend_from_slice(&chunk);
    }
    Ok(out)
}

#[tokio::test]
async fn posts_json_with_headers_and_streams_the_body() {
    let server = TestServer::start(|_, _| {
        Reply::ok("event: ping\ndata: {}\n\n")
            .header("Content-Type", "text/event-stream")
            .header("request-id", "req_1")
            .without_length()
    })
    .await;
    let mut response = client(&server)
        .send_stream(request(&server, API), never())
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    assert!(response.is_success());
    assert_eq!(response.header("Request-Id"), Some("req_1"));
    assert_eq!(
        read_all(&mut response).await.unwrap(),
        b"event: ping\ndata: {}\n\n"
    );
    assert_eq!(response.chunk().await.unwrap(), None);

    let seen = &server.seen()[0];
    assert_eq!(seen.method, "POST");
    assert_eq!(seen.target, "/v1/messages");
    assert_eq!(seen.body, br#"{"stream":true}"#);
    assert_eq!(seen.header("content-type"), Some("application/json"));
    assert_eq!(seen.header("x-api-key"), Some("sk-ant-test-KEY"));
    assert_eq!(seen.header("anthropic-version"), Some("2026-10-21"));
    assert!(!format!("{response:?}").contains("KEY"));
}

#[tokio::test]
async fn hosts_not_allowed_for_the_purpose_are_refused_before_sending() {
    let server = TestServer::start(|_, _| Reply::ok("x")).await;
    let client = client(&server);
    // On the list, but only for metadata.
    let err = client
        .send_stream(request(&server, OTHER), never())
        .await
        .unwrap_err();
    assert_eq!(err.block_reason(), Some(BlockReason::HostNotAllowed));
    let err = client
        .send_stream(request(&server, "evil.example.com"), never())
        .await
        .unwrap_err();
    assert_eq!(err.block_reason(), Some(BlockReason::HostNotAllowed));
    // Link-out is never fetched.
    let err = client
        .send_stream(request(&server, API).purpose(HostPurpose::LinkOut), never())
        .await
        .unwrap_err();
    assert_eq!(err.block_reason(), Some(BlockReason::HostNotAllowed));
    assert_eq!(server.count(), 0);
}

#[tokio::test]
async fn production_client_refuses_plain_http() {
    let allow = AllowList::new([(API, HostPurpose::Assistant)]).unwrap();
    let client = NetClient::new(allow, NetConfig::default()).unwrap();
    let url = Url::parse("http://api.anthropic.com/v1/messages").unwrap();
    let err = client
        .send_stream(
            Request::post_json(url, b"{}".to_vec()).purpose(HostPurpose::Assistant),
            never(),
        )
        .await
        .unwrap_err();
    assert_eq!(err.block_reason(), Some(BlockReason::NotHttps));
}

#[tokio::test]
async fn redirects_are_errors_and_never_followed() {
    let server = TestServer::start(|_, _| {
        Reply::status(307).header("Location", "http://api.anthropic.com/elsewhere")
    })
    .await;
    let err = client(&server)
        .send_stream(request(&server, API), never())
        .await
        .unwrap_err();
    assert!(
        matches!(err, NetError::RedirectRefused { status: 307, .. }),
        "{err}"
    );
    assert_eq!(server.count(), 1);
}

#[tokio::test]
async fn retryable_statuses_are_retried_before_the_stream_starts() {
    let server = TestServer::start(|_, i| match i {
        0 => Reply::status(529).header("Retry-After", "0").body("{}"),
        1 => Reply::status(503).body("{}"),
        _ => Reply::ok("data: done\n\n"),
    })
    .await;
    let mut response = client(&server)
        .send_stream(request(&server, API), never())
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    assert_eq!(response.attempts(), 3);
    assert_eq!(read_all(&mut response).await.unwrap(), b"data: done\n\n");
    assert_eq!(server.count(), 3);
}

#[tokio::test]
async fn the_last_error_answer_is_returned_with_its_capped_body() {
    let body = r#"{"type":"error","error":{"type":"overloaded_error","message":"Overloaded"}}"#;
    let server = TestServer::start(move |_, _| Reply::status(529).body(body)).await;
    let response = client(&server)
        .send_stream(request(&server, API), never())
        .await
        .unwrap();
    assert_eq!(response.status(), 529);
    assert_eq!(response.attempts(), 3);
    assert_eq!(response.error_body(), body.as_bytes());
    assert_eq!(server.count(), 3);

    // A client error is not retried.
    let big = "x".repeat(crate::STREAM_ERROR_BODY_MAX + 10);
    let server = TestServer::start(move |_, _| Reply::status(400).body(big.clone())).await;
    let mut response = client(&server)
        .send_stream(request(&server, API), never())
        .await
        .unwrap();
    assert_eq!(response.status(), 400);
    assert_eq!(response.error_body().len(), crate::STREAM_ERROR_BODY_MAX);
    assert_eq!(response.chunk().await.unwrap(), None);
    assert_eq!(server.count(), 1);
}

#[tokio::test]
async fn a_long_retry_after_returns_the_answer_instead_of_waiting() {
    let server =
        TestServer::start(|_, _| Reply::status(429).header("Retry-After", "600").body("{}")).await;
    let started = Instant::now();
    let response = client(&server)
        .send_stream(request(&server, API), never())
        .await
        .unwrap();
    assert_eq!(response.status(), 429);
    assert_eq!(server.count(), 1);
    assert!(started.elapsed() < Duration::from_secs(2));
}

#[tokio::test]
async fn a_silent_stream_fails_after_the_idle_timeout() {
    let server = TestServer::start(|_, _| {
        Reply::ok("data: first\n\n")
            .without_length()
            .linger(Duration::from_secs(5))
    })
    .await;
    let mut response = client(&server)
        .send_stream(
            request(&server, API).idle_timeout(Duration::from_millis(300)),
            never(),
        )
        .await
        .unwrap();
    let first = response.chunk().await.unwrap().unwrap();
    assert_eq!(first, b"data: first\n\n");
    let started = Instant::now();
    let err = response.chunk().await.unwrap_err();
    assert!(matches!(err, NetError::Network { .. }), "{err}");
    assert!(err.to_string().contains("no data"), "{err}");
    assert!(started.elapsed() < Duration::from_secs(3));
    // After a failure the stream is over.
    assert_eq!(response.chunk().await.unwrap(), None);
}

#[tokio::test]
async fn the_overall_deadline_ends_the_stream() {
    let server = TestServer::start(|_, _| {
        Reply::ok("data: first\n\n")
            .without_length()
            .linger(Duration::from_secs(5))
    })
    .await;
    let mut response = client(&server)
        .send_stream(
            request(&server, API)
                .timeout(Duration::from_millis(400))
                .idle_timeout(Duration::from_secs(10)),
            never(),
        )
        .await
        .unwrap();
    let _ = response.chunk().await.unwrap();
    let err = response.chunk().await.unwrap_err();
    assert!(
        matches!(err, NetError::DeadlineExceeded | NetError::Network { .. }),
        "{err}"
    );
}

#[tokio::test]
async fn cancel_ends_a_running_stream_promptly() {
    let server = TestServer::start(|_, _| {
        Reply::ok("data: first\n\n")
            .without_length()
            .linger(Duration::from_secs(10))
    })
    .await;
    let (tx, rx) = watch::channel(false);
    let mut response = client(&server)
        .send_stream(request(&server, API), rx)
        .await
        .unwrap();
    let _ = response.chunk().await.unwrap();
    let started = Instant::now();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(100)).await;
        let _ = tx.send(true);
    });
    let err = response.chunk().await.unwrap_err();
    assert!(matches!(err, NetError::Cancelled), "{err}");
    assert!(started.elapsed() < Duration::from_secs(2));
}

#[tokio::test]
async fn cancel_before_the_head_and_during_a_retry_wait() {
    let server = TestServer::start(|_, _| Reply::ok("x").delay(Duration::from_secs(5))).await;
    let (tx, rx) = watch::channel(false);
    let client = client(&server);
    let started = Instant::now();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(100)).await;
        let _ = tx.send(true);
    });
    let err = client
        .send_stream(request(&server, API), rx)
        .await
        .unwrap_err();
    assert!(matches!(err, NetError::Cancelled), "{err}");
    assert!(started.elapsed() < Duration::from_secs(2));

    let (tx, rx) = watch::channel(true);
    let err = client
        .send_stream(request(&server, API), rx)
        .await
        .unwrap_err();
    assert!(matches!(err, NetError::Cancelled), "{err}");
    drop(tx);
}

#[tokio::test]
async fn bad_headers_fail_before_sending() {
    let server = TestServer::start(|_, _| Reply::ok("x")).await;
    let err = client(&server)
        .send_stream(
            request(&server, API).secret_header("x-other", SecretValue::new("bad\nvalue")),
            never(),
        )
        .await
        .unwrap_err();
    assert!(matches!(err, NetError::InvalidRequest(_)), "{err}");
    assert_eq!(server.count(), 0);
}
