//! End-to-end tests of `NetClient::download` against the loopback server in `testing.rs`.
//! Compiled only with `cfg(test)`; no test reaches the internet.

use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use dm_core::{
    candidate::{HashAlgorithm, PublishedHash},
    error::BlockReason,
    ipc::HostPurpose,
};
use sha1::Sha1;
use sha2::{Digest, Sha256};
use url::Url;

use crate::{
    AllowList, DownloadProgress, DownloadRequest, HostLimits, NetClient, NetConfig, NetError,
    RetryPolicy,
    testing::{Reply, TestServer},
};

const FILES: &str = "files.example.com";
const MIRROR: &str = "mirror.example.com";
const METADATA: &str = "www.catalog.update.microsoft.com";

fn allow() -> AllowList {
    AllowList::new([
        (FILES, HostPurpose::Download),
        (MIRROR, HostPurpose::Download),
        (METADATA, HostPurpose::Metadata),
    ])
    .unwrap()
}

fn client(server: &TestServer) -> NetClient {
    let config = NetConfig {
        label: "download-test",
        retry: RetryPolicy {
            max_attempts: 3,
            base_delay: Duration::from_millis(10),
            max_delay: Duration::from_millis(40),
            max_retry_after: Duration::from_secs(2),
        },
        default_limits: HostLimits::new(8, Duration::ZERO, Duration::ZERO),
        ..NetConfig::default()
    };
    NetClient::loopback_for_tests(allow(), config, server.port).unwrap()
}

fn url(server: &TestServer, host: &str, path: &str) -> Url {
    Url::parse(&format!("http://{host}:{}{path}", server.port)).unwrap()
}

/// A fresh, empty folder under the system temp folder.
fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "dm-net-download-{name}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or_default()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// 300 KiB that are not all alike, so a misplaced range shows in the hash.
fn payload() -> Vec<u8> {
    (0..300 * 1024u32)
        .map(|i| (i.wrapping_mul(31) ^ (i >> 7)) as u8)
        .collect()
}

fn sha256(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

fn published_sha256(bytes: &[u8]) -> PublishedHash {
    PublishedHash {
        algorithm: HashAlgorithm::Sha256,
        hex: sha256(bytes),
    }
}

fn assert_nothing_left(dest: &Path) {
    assert!(!dest.exists(), "destination must not exist");
    assert!(
        !crate::part_path(dest).unwrap().exists(),
        "the .part file must be removed"
    );
}

type Seen = Arc<Mutex<Vec<DownloadProgress>>>;

fn recorder() -> (Seen, impl FnMut(DownloadProgress) + Send) {
    let seen: Seen = Arc::default();
    let sink = Arc::clone(&seen);
    (seen, move |p| sink.lock().unwrap().push(p))
}

#[tokio::test]
async fn downloads_checks_size_and_hash_then_renames() {
    let body = payload();
    let served = body.clone();
    let server = TestServer::start(move |_, _| Reply::ok(served.clone())).await;
    let dir = temp_dir("ok");
    let dest = dir.join("package.cab");
    let (progress, on_progress) = recorder();
    let done = client(&server)
        .download(
            DownloadRequest::new(url(&server, FILES, "/d/pkg_0123.cab"), &dest)
                .expected_size(Some(body.len() as u64))
                .hashes(vec![published_sha256(&body)]),
            on_progress,
        )
        .await
        .unwrap();
    assert_eq!(done.path, dest);
    assert_eq!(done.size, body.len() as u64);
    assert_eq!(done.sha256, sha256(&body));
    assert_eq!(done.checked, Some(HashAlgorithm::Sha256));
    assert_eq!(done.attempts, 1);
    assert!(!done.resumed);
    assert_eq!(std::fs::read(&dest).unwrap(), body);
    assert!(!crate::part_path(&dest).unwrap().exists());

    let progress = progress.lock().unwrap().clone();
    assert_eq!(progress.first().unwrap().done_bytes, 0);
    assert_eq!(progress.last().unwrap().done_bytes, body.len() as u64);
    assert!(
        progress
            .windows(2)
            .all(|w| w[0].done_bytes <= w[1].done_bytes)
    );
    assert!(
        progress
            .iter()
            .all(|p| p.total_bytes == Some(body.len() as u64))
    );
    let seen = server.seen();
    assert_eq!(seen[0].method, "GET");
    assert_eq!(seen[0].header("range"), None);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn without_published_hashes_sha256_is_still_reported() {
    let server = TestServer::start(|_, _| Reply::ok("abc")).await;
    let dir = temp_dir("nohash");
    let dest = dir.join("package.cab");
    let done = client(&server)
        .download(
            DownloadRequest::new(url(&server, FILES, "/x.cab"), &dest),
            |_| {},
        )
        .await
        .unwrap();
    assert_eq!(done.checked, None);
    assert_eq!(
        done.sha256,
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn a_hash_mismatch_fails_closed_and_leaves_no_file() {
    let body = payload();
    let served = body.clone();
    let server = TestServer::start(move |_, _| Reply::ok(served.clone())).await;
    let dir = temp_dir("mismatch");
    let dest = dir.join("package.cab");
    let mut wrong = body.clone();
    wrong[0] ^= 1;
    let err = client(&server)
        .download(
            DownloadRequest::new(url(&server, FILES, "/x.cab"), &dest)
                .hashes(vec![published_sha256(&wrong)]),
            |_| {},
        )
        .await
        .unwrap_err();
    match err {
        NetError::HashMismatch {
            algorithm,
            expected,
            actual,
            ..
        } => {
            assert_eq!(algorithm, HashAlgorithm::Sha256);
            assert_eq!(expected, sha256(&wrong));
            assert_eq!(actual, sha256(&body));
        }
        other => panic!("{other:?}"),
    }
    assert_nothing_left(&dest);
    // Not retried: a mismatch is final.
    assert_eq!(server.count(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn sha1_alone_is_checked_and_reported() {
    let body = payload();
    let served = body.clone();
    let server = TestServer::start(move |_, _| Reply::ok(served.clone())).await;
    let dir = temp_dir("sha1");
    let sha1 = hex::encode(Sha1::digest(&body)).to_ascii_uppercase();
    let done = client(&server)
        .download(
            DownloadRequest::new(url(&server, FILES, "/x.cab"), dir.join("a.cab")).hashes(vec![
                PublishedHash {
                    algorithm: HashAlgorithm::Sha1,
                    hex: sha1,
                },
            ]),
            |_| {},
        )
        .await
        .unwrap();
    assert_eq!(done.checked, Some(HashAlgorithm::Sha1));
    let err = client(&server)
        .download(
            DownloadRequest::new(url(&server, FILES, "/x.cab"), dir.join("b.cab")).hashes(vec![
                PublishedHash {
                    algorithm: HashAlgorithm::Sha1,
                    hex: "0".repeat(40),
                },
            ]),
            |_| {},
        )
        .await
        .unwrap_err();
    assert!(matches!(
        err,
        NetError::HashMismatch {
            algorithm: HashAlgorithm::Sha1,
            ..
        }
    ));
    assert_nothing_left(&dir.join("b.cab"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn sizes_must_match_the_published_size() {
    let server = TestServer::start(|seen, _| {
        if seen.target.starts_with("/declared") {
            Reply::ok(vec![7u8; 100])
        } else {
            Reply::ok(vec![7u8; 100]).without_length()
        }
    })
    .await;
    let dir = temp_dir("size");
    // `Content-Length` differs: refused before the body.
    let dest = dir.join("a.cab");
    let err = client(&server)
        .download(
            DownloadRequest::new(url(&server, FILES, "/declared"), &dest).expected_size(Some(99)),
            |_| {},
        )
        .await
        .unwrap_err();
    assert!(matches!(
        err,
        NetError::SizeMismatch {
            expected: 99,
            actual: 100,
            ..
        }
    ));
    assert_nothing_left(&dest);
    // No `Content-Length`: the bytes received are compared at the end.
    let dest = dir.join("b.cab");
    let err = client(&server)
        .download(
            DownloadRequest::new(url(&server, FILES, "/undeclared"), &dest)
                .expected_size(Some(101)),
            |_| {},
        )
        .await
        .unwrap_err();
    assert!(matches!(
        err,
        NetError::SizeMismatch {
            expected: 101,
            actual: 100,
            ..
        }
    ));
    assert_nothing_left(&dest);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn the_size_cap_applies_with_and_without_content_length() {
    let server = TestServer::start(|seen, _| {
        if seen.target.starts_with("/declared") {
            Reply::ok(vec![1u8; 5000])
        } else {
            Reply::ok(vec![1u8; 5000]).without_length()
        }
    })
    .await;
    let dir = temp_dir("cap");
    for path in ["/declared", "/undeclared"] {
        let dest = dir.join(format!("{}.cab", &path[1..]));
        let err = client(&server)
            .download(
                DownloadRequest::new(url(&server, FILES, path), &dest).max_bytes(4096),
                |_| {},
            )
            .await
            .unwrap_err();
        assert!(
            matches!(err, NetError::TooLarge { limit: 4096, .. }),
            "{path}: {err:?}"
        );
        assert_nothing_left(&dest);
    }
    // A published size above the cap is refused before connecting.
    let before = server.count();
    let err = client(&server)
        .download(
            DownloadRequest::new(url(&server, FILES, "/declared"), dir.join("c.cab"))
                .max_bytes(4096)
                .expected_size(Some(5000)),
            |_| {},
        )
        .await
        .unwrap_err();
    assert!(matches!(err, NetError::TooLarge { .. }));
    assert_eq!(server.count(), before);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn hosts_without_the_download_purpose_are_never_contacted() {
    let server = TestServer::start(|_, _| Reply::ok("x")).await;
    let dir = temp_dir("blocked");
    for (host, reason) in [
        (METADATA, BlockReason::HostNotAllowed),
        ("evil.example.com", BlockReason::HostNotAllowed),
    ] {
        let dest = dir.join("package.cab");
        let err = client(&server)
            .download(
                DownloadRequest::new(url(&server, host, "/x.cab"), &dest),
                |_| {},
            )
            .await
            .unwrap_err();
        assert_eq!(err.block_reason(), Some(reason), "{host}");
        assert_nothing_left(&dest);
    }
    let https = Url::parse(&format!("https://{FILES}/x.cab")).unwrap();
    let err = client(&server)
        .download(DownloadRequest::new(https, dir.join("y.cab")), |_| {})
        .await
        .unwrap_err();
    assert_eq!(err.block_reason(), Some(BlockReason::NotHttps));
    assert_eq!(server.count(), 0);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn redirects_are_followed_only_to_download_hosts() {
    let port = Arc::new(Mutex::new(0u16));
    let p = Arc::clone(&port);
    let server =
        TestServer::start(move |seen, _| {
            let port = *p.lock().unwrap();
            match seen.target.as_str() {
                "/good" => Reply::status(302)
                    .header("Location", &format!("http://{MIRROR}:{port}/file.cab")),
                "/bad" => Reply::status(302)
                    .header("Location", &format!("http://{METADATA}:{port}/file.cab")),
                _ => Reply::ok("payload"),
            }
        })
        .await;
    *port.lock().unwrap() = server.port;
    let dir = temp_dir("redirect");
    let done = client(&server)
        .download(
            DownloadRequest::new(url(&server, FILES, "/good"), dir.join("a.cab")),
            |_| {},
        )
        .await
        .unwrap();
    assert_eq!(std::fs::read(&done.path).unwrap(), b"payload");
    let hosts: Vec<String> = server
        .seen()
        .iter()
        .map(|s| s.header("host").unwrap_or_default().to_owned())
        .collect();
    assert!(hosts[1].starts_with(MIRROR), "{hosts:?}");

    let before = server.count();
    let dest = dir.join("b.cab");
    let err = client(&server)
        .download(
            DownloadRequest::new(url(&server, FILES, "/bad"), &dest),
            |_| {},
        )
        .await
        .unwrap_err();
    assert_eq!(err.block_reason(), Some(BlockReason::RedirectNotAllowed));
    assert_eq!(server.count(), before + 1, "the target was never contacted");
    assert_nothing_left(&dest);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn a_broken_body_resumes_with_range_and_if_range() {
    let body = payload();
    let served = body.clone();
    let cut = 100_000usize;
    let server = TestServer::start(move |seen, index| {
        let total = served.len();
        if index == 0 {
            // Announce the whole length, send part of it, hang up.
            return Reply::ok(served[..cut].to_vec())
                .without_length()
                .header("Content-Length", &total.to_string())
                .header("Accept-Ranges", "bytes")
                .header("ETag", "\"v1\"");
        }
        let range = seen.header("range").unwrap_or_default().to_owned();
        let start: usize = range
            .strip_prefix("bytes=")
            .and_then(|r| r.strip_suffix('-'))
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        Reply::status(206)
            .body(served[start..].to_vec())
            .header(
                "Content-Range",
                &format!("bytes {start}-{}/{total}", total - 1),
            )
            .header("ETag", "\"v1\"")
    })
    .await;
    let dir = temp_dir("resume");
    let dest = dir.join("package.cab");
    let done = client(&server)
        .download(
            DownloadRequest::new(url(&server, FILES, "/x.cab"), &dest)
                .expected_size(Some(body.len() as u64))
                .hashes(vec![published_sha256(&body)]),
            |_| {},
        )
        .await
        .unwrap();
    assert!(done.resumed);
    assert_eq!(done.attempts, 2);
    assert_eq!(done.sha256, sha256(&body));
    assert_eq!(std::fs::read(&dest).unwrap(), body);
    let seen = server.seen();
    assert_eq!(
        seen[1].header("range"),
        Some(format!("bytes={cut}-").as_str())
    );
    assert_eq!(seen[1].header("if-range"), Some("\"v1\""));
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn a_server_that_ignores_range_starts_the_file_over() {
    let body = payload();
    let served = body.clone();
    let server = TestServer::start(move |_, index| {
        if index == 0 {
            Reply::ok(served[..5000].to_vec())
                .without_length()
                .header("Content-Length", &served.len().to_string())
                .header("Accept-Ranges", "bytes")
                .header("Last-Modified", "Wed, 21 Oct 2015 07:28:00 GMT")
        } else {
            Reply::ok(served.clone())
        }
    })
    .await;
    let dir = temp_dir("restart");
    let dest = dir.join("package.cab");
    let (progress, on_progress) = recorder();
    let done = client(&server)
        .download(
            DownloadRequest::new(url(&server, FILES, "/x.cab"), &dest)
                .hashes(vec![published_sha256(&body)]),
            on_progress,
        )
        .await
        .unwrap();
    assert!(!done.resumed);
    assert_eq!(done.attempts, 2);
    assert_eq!(std::fs::read(&dest).unwrap(), body);
    assert_eq!(
        server.seen()[1].header("if-range"),
        Some("Wed, 21 Oct 2015 07:28:00 GMT")
    );
    // Each response starts with a report; the second one starts over at 0.
    let progress = progress.lock().unwrap().clone();
    assert_eq!(progress.iter().filter(|p| p.done_bytes == 0).count(), 2);
    assert_eq!(progress.last().unwrap().done_bytes, body.len() as u64);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn without_range_support_a_broken_body_is_fetched_again_whole() {
    let body = payload();
    let served = body.clone();
    let server = TestServer::start(move |_, index| {
        if index == 0 {
            Reply::ok(served[..5000].to_vec())
                .without_length()
                .header("Content-Length", &served.len().to_string())
        } else {
            Reply::ok(served.clone())
        }
    })
    .await;
    let dir = temp_dir("norange");
    let done = client(&server)
        .download(
            DownloadRequest::new(url(&server, FILES, "/x.cab"), dir.join("p.cab"))
                .hashes(vec![published_sha256(&body)]),
            |_| {},
        )
        .await
        .unwrap();
    assert_eq!(done.attempts, 2);
    assert_eq!(server.seen()[1].header("range"), None);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn transient_statuses_are_retried_and_final_ones_are_not() {
    let server = TestServer::start(|seen, index| match seen.target.as_str() {
        "/flaky" if index == 0 => Reply::status(503),
        "/flaky" => Reply::ok("ok"),
        _ => Reply::status(404),
    })
    .await;
    let dir = temp_dir("status");
    let done = client(&server)
        .download(
            DownloadRequest::new(url(&server, FILES, "/flaky"), dir.join("a.cab")),
            |_| {},
        )
        .await
        .unwrap();
    assert_eq!(done.attempts, 2);
    let before = server.count();
    let dest = dir.join("b.cab");
    let err = client(&server)
        .download(
            DownloadRequest::new(url(&server, FILES, "/gone"), &dest),
            |_| {},
        )
        .await
        .unwrap_err();
    assert!(
        matches!(err, NetError::Status { status: 404, .. }),
        "{err:?}"
    );
    assert_eq!(server.count(), before + 1);
    assert_nothing_left(&dest);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn existing_files_are_never_overwritten() {
    let server = TestServer::start(|_, _| Reply::ok("new")).await;
    let dir = temp_dir("exists");
    let dest = dir.join("package.cab");
    std::fs::write(&dest, b"old").unwrap();
    let err = client(&server)
        .download(
            DownloadRequest::new(url(&server, FILES, "/x"), &dest),
            |_| {},
        )
        .await
        .unwrap_err();
    assert!(matches!(err, NetError::File { .. }), "{err:?}");
    assert_eq!(std::fs::read(&dest).unwrap(), b"old");

    let dest = dir.join("other.cab");
    let part = crate::part_path(&dest).unwrap();
    std::fs::write(&part, b"leftover").unwrap();
    let err = client(&server)
        .download_cancellable(
            DownloadRequest::new(url(&server, FILES, "/x"), &dest),
            |_| {},
            std::future::pending::<()>(),
        )
        .await
        .unwrap_err();
    assert!(matches!(err, NetError::File { .. }), "{err:?}");
    // Not this download's file: left alone.
    assert_eq!(std::fs::read(&part).unwrap(), b"leftover");
    assert_eq!(server.count(), 0);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn cancel_and_deadline_stop_promptly_and_remove_the_part_file() {
    let server = TestServer::start(|_, _| Reply::ok("late").delay(Duration::from_secs(10))).await;
    let dir = temp_dir("cancel");
    let dest = dir.join("a.cab");
    let started = Instant::now();
    let err = client(&server)
        .download_cancellable(
            DownloadRequest::new(url(&server, FILES, "/x"), &dest),
            |_| {},
            tokio::time::sleep(Duration::from_millis(100)),
        )
        .await
        .unwrap_err();
    assert!(matches!(err, NetError::Cancelled));
    assert!(started.elapsed() < Duration::from_secs(5));
    assert_nothing_left(&dest);

    let dest = dir.join("b.cab");
    let started = Instant::now();
    let err = client(&server)
        .download(
            DownloadRequest::new(url(&server, FILES, "/x"), &dest)
                .deadline(Instant::now() + Duration::from_millis(100)),
            |_| {},
        )
        .await
        .unwrap_err();
    assert!(matches!(err, NetError::DeadlineExceeded));
    assert!(started.elapsed() < Duration::from_secs(5));
    assert_nothing_left(&dest);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn a_stalled_body_counts_as_a_failed_attempt() {
    let server = TestServer::start(|_, index| {
        if index == 0 {
            // Headers promise a body; the connection stays open without sending it.
            Reply::ok(Vec::new())
                .without_length()
                .header("Content-Length", "10")
                .linger(Duration::from_secs(10))
        } else {
            Reply::ok(vec![3u8; 10])
        }
    })
    .await;
    let dir = temp_dir("idle");
    let done = client(&server)
        .download(
            DownloadRequest::new(url(&server, FILES, "/x"), dir.join("a.cab"))
                .idle_timeout(Duration::from_millis(200)),
            |_| {},
        )
        .await
        .unwrap();
    assert_eq!(done.size, 10);
    assert_eq!(done.attempts, 2);
    let _ = std::fs::remove_dir_all(&dir);
}
