//! Package downloads (ARCHITECTURE.md 11.1, and 11.2 steps 1 to 3).
//!
//! [`NetClient::download`] streams one package to `<dest>.part`, hashing while it writes,
//! and renames the file to `dest` only after every check passed:
//!
//! - step 1, transport: the URL and every redirect hop are rewritten and must pass the
//!   allow-list check for [`HostPurpose::Download`], exactly like metadata requests;
//! - step 2, size: a `Content-Length` (or `Content-Range` total) above the cap or different
//!   from the published size fails before the body is read, and the bytes received must
//!   equal the published size;
//! - step 3, hashes: SHA-256 is always computed (the app reports it to the helper and to
//!   history); every published hash (SHA-512, SHA-256, SHA-1, MD5) is computed in the same
//!   pass and must match. A mismatch fails closed: the `.part` file is deleted. SHA-1 and
//!   MD5 only detect corruption; [`Downloaded::checked`] names the strongest one that
//!   matched, so the caller can tell.
//!
//! The app names every file itself: `dest` comes from the job, never from the server or
//! from `PackageRef::file_name`. Neither `dest` nor `<dest>.part` may exist beforehand;
//! the `.part` file is created new.
//!
//! Resume: when an attempt fails mid-body and the server announced `Accept-Ranges: bytes`
//! with a validator (a strong `ETag`, else `Last-Modified`), the next attempt asks for the
//! rest with `Range` and `If-Range`. A `206` whose range starts where the file ends is
//! appended, and the running hashes continue, so the final hashes always cover the whole
//! file. A `200` instead starts the file over. Retries follow the client's
//! [`crate::RetryPolicy`], with the same backoff, `Retry-After` handling and host gates as
//! metadata requests.
//!
//! Cancellation: [`NetClient::download_cancellable`] stops at once when its cancel future
//! completes; a [`DownloadRequest::deadline`] bounds the whole download. Either way, and on
//! every error, the `.part` file is removed.
//!
//! Logging: one `net.request` span per HTTP exchange (as for metadata, with `method =
//! "GET"`), and one `download finished` line with the size and SHA-256 (ARCHITECTURE.md
//! 16). URLs are logged as host and path only.

use std::{
    fmt,
    path::{Path, PathBuf},
    time::{Duration, Instant, SystemTime},
};

use dm_core::{
    candidate::{HashAlgorithm, PublishedHash},
    ipc::HostPurpose,
};
use md5::Md5;
use reqwest::header::{
    ACCEPT_RANGES, CONTENT_RANGE, ETAG, IF_RANGE, LAST_MODIFIED, LOCATION, RANGE, RETRY_AFTER,
};
use sha1::Sha1;
use sha2::{Digest, Sha256, Sha512};
use tokio::io::{AsyncSeekExt, AsyncWriteExt, BufWriter};
use tracing::{Instrument, field};
use url::Url;

use crate::{
    client::{NetClient, describe, duration_ms, header_string, log_path},
    error::{NetError, redact_url},
    policy::{
        Hop, HopRules, RetryDecision, decide_retry, is_retryable_status, next_hop,
        parse_retry_after,
    },
};

/// The largest package the app downloads (ARCHITECTURE.md 11.1).
pub const DOWNLOAD_MAX_BYTES: u64 = 4 << 30;

/// Default time without any body bytes before an attempt counts as failed.
pub const DEFAULT_IDLE_TIMEOUT: Duration = Duration::from_secs(60);

/// Default total time for one attempt, connect to end of body. Packages are large, so this
/// replaces the client's metadata `request_timeout`; stalls are caught by the idle timeout.
pub const DEFAULT_ATTEMPT_TIMEOUT: Duration = Duration::from_secs(2 * 60 * 60);

/// Progress is reported at most once per this many bytes, plus at the start of each
/// response and at the end.
const PROGRESS_STEP: u64 = 256 * 1024;

/// Bytes buffered before they go to the file.
const WRITE_BUFFER: usize = 1 << 20;

/// One package download. Build it with [`DownloadRequest::new`] and the setters.
#[derive(Clone)]
pub struct DownloadRequest {
    pub(crate) url: Url,
    pub(crate) dest: PathBuf,
    pub(crate) expected_size: Option<u64>,
    pub(crate) hashes: Vec<PublishedHash>,
    pub(crate) max_bytes: u64,
    pub(crate) idle_timeout: Duration,
    pub(crate) attempt_timeout: Duration,
    pub(crate) deadline: Option<Instant>,
}

impl DownloadRequest {
    /// Downloads `url` (an allow-listed `Download` host) to `dest`, a path the caller named
    /// itself, such as `work\<job>\<item>\package.cab` (ARCHITECTURE.md 11.1). The bytes go
    /// to `<dest>.part` first.
    pub fn new(url: Url, dest: impl Into<PathBuf>) -> Self {
        Self {
            url,
            dest: dest.into(),
            expected_size: None,
            hashes: Vec::new(),
            max_bytes: DOWNLOAD_MAX_BYTES,
            idle_timeout: DEFAULT_IDLE_TIMEOUT,
            attempt_timeout: DEFAULT_ATTEMPT_TIMEOUT,
            deadline: None,
        }
    }

    /// The size the source published (`PackageRef::size_bytes`). The download must have
    /// exactly this many bytes.
    pub fn expected_size(mut self, size: Option<u64>) -> Self {
        self.expected_size = size;
        self
    }

    /// The hashes the source published (`PackageRef::hashes`). Each must match.
    pub fn hashes(mut self, hashes: Vec<PublishedHash>) -> Self {
        self.hashes = hashes;
        self
    }

    /// A lower size cap; it cannot raise [`DOWNLOAD_MAX_BYTES`].
    pub fn max_bytes(mut self, limit: u64) -> Self {
        self.max_bytes = limit.min(DOWNLOAD_MAX_BYTES);
        self
    }

    /// How long an attempt may receive no body bytes. Default [`DEFAULT_IDLE_TIMEOUT`].
    pub fn idle_timeout(mut self, timeout: Duration) -> Self {
        self.idle_timeout = timeout;
        self
    }

    /// Total time for one attempt. Default [`DEFAULT_ATTEMPT_TIMEOUT`].
    pub fn attempt_timeout(mut self, timeout: Duration) -> Self {
        self.attempt_timeout = timeout;
        self
    }

    /// The whole download, retries included, must finish by `deadline`
    /// (`NetError::DeadlineExceeded` otherwise), for example a job's time budget.
    pub fn deadline(mut self, deadline: Instant) -> Self {
        self.deadline = Some(deadline);
        self
    }

    pub fn url(&self) -> &Url {
        &self.url
    }

    pub fn dest(&self) -> &Path {
        &self.dest
    }
}

impl fmt::Debug for DownloadRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // The URL is redacted and the path cut to its file name (ARCHITECTURE.md 16).
        f.debug_struct("DownloadRequest")
            .field("url", &redact_url(&self.url))
            .field("dest", &file_name(&self.dest))
            .field("expected_size", &self.expected_size)
            .field("hashes", &self.hashes.len())
            .field("max_bytes", &self.max_bytes)
            .finish_non_exhaustive()
    }
}

/// Bytes on disk so far, and the total when the server announced it. `done_bytes` can go
/// back to 0 when a server ignores a resume request and the file starts over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DownloadProgress {
    pub done_bytes: u64,
    pub total_bytes: Option<u64>,
}

/// A finished, checked download.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Downloaded {
    /// The request's `dest`.
    pub path: PathBuf,
    pub size: u64,
    /// Lowercase hex SHA-256 of the whole file, published or not.
    pub sha256: String,
    /// The strongest published hash, all of which matched; `None` when the source
    /// published none. SHA-1 and MD5 grant no trust (ARCHITECTURE.md 11.2 step 3).
    pub checked: Option<HashAlgorithm>,
    /// Attempts it took, including the first.
    pub attempts: u32,
    /// At least one attempt continued a partial file with `Range`.
    pub resumed: bool,
}

/// `<dest>.part`, where the bytes go until every check passed.
pub fn part_path(dest: &Path) -> Result<PathBuf, NetError> {
    let name = dest
        .file_name()
        .ok_or_else(|| NetError::InvalidRequest("the destination has no file name".into()))?;
    let mut part = name.to_os_string();
    part.push(".part");
    Ok(dest.with_file_name(part))
}

/// Checks the published hashes: hex digits of the right length for the algorithm, at
/// most one value per algorithm. Returns them lowercased.
pub fn normalize_hashes(hashes: &[PublishedHash]) -> Result<Vec<PublishedHash>, NetError> {
    let mut out: Vec<PublishedHash> = Vec::with_capacity(hashes.len());
    for hash in hashes {
        let hex = hash.hex.trim().to_ascii_lowercase();
        let digits = match hash.algorithm {
            HashAlgorithm::Sha512 => 128,
            HashAlgorithm::Sha256 => 64,
            HashAlgorithm::Sha1 => 40,
            HashAlgorithm::Md5 => 32,
        };
        if hex.len() != digits || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(NetError::InvalidRequest(format!(
                "the published {:?} is not {digits} hex digits",
                hash.algorithm
            )));
        }
        match out.iter().find(|h| h.algorithm == hash.algorithm) {
            Some(known) if known.hex != hex => {
                return Err(NetError::InvalidRequest(format!(
                    "two different {:?} values were published",
                    hash.algorithm
                )));
            }
            Some(_) => {}
            None => out.push(PublishedHash {
                algorithm: hash.algorithm,
                hex,
            }),
        }
    }
    Ok(out)
}

/// Strongest first, as ARCHITECTURE.md 11.2 step 3 orders them.
fn strength(algorithm: HashAlgorithm) -> u8 {
    match algorithm {
        HashAlgorithm::Sha512 => 0,
        HashAlgorithm::Sha256 => 1,
        HashAlgorithm::Sha1 => 2,
        HashAlgorithm::Md5 => 3,
    }
}

/// The running hashes of one download: SHA-256 always, the others when published.
struct Hashers {
    sha256: Sha256,
    sha512: Option<Sha512>,
    sha1: Option<Sha1>,
    md5: Option<Md5>,
}

impl Hashers {
    fn new(published: &[PublishedHash]) -> Self {
        let has = |a: HashAlgorithm| published.iter().any(|h| h.algorithm == a);
        Self {
            sha256: Sha256::new(),
            sha512: has(HashAlgorithm::Sha512).then(Sha512::new),
            sha1: has(HashAlgorithm::Sha1).then(Sha1::new),
            md5: has(HashAlgorithm::Md5).then(Md5::new),
        }
    }

    fn update(&mut self, bytes: &[u8]) {
        self.sha256.update(bytes);
        if let Some(h) = &mut self.sha512 {
            h.update(bytes);
        }
        if let Some(h) = &mut self.sha1 {
            h.update(bytes);
        }
        if let Some(h) = &mut self.md5 {
            h.update(bytes);
        }
    }

    /// Lowercase hex digests: SHA-256, then each other one computed.
    fn finish(self) -> (String, Vec<(HashAlgorithm, String)>) {
        let mut others = Vec::new();
        if let Some(h) = self.sha512 {
            others.push((HashAlgorithm::Sha512, hex::encode(h.finalize())));
        }
        if let Some(h) = self.sha1 {
            others.push((HashAlgorithm::Sha1, hex::encode(h.finalize())));
        }
        if let Some(h) = self.md5 {
            others.push((HashAlgorithm::Md5, hex::encode(h.finalize())));
        }
        (hex::encode(self.sha256.finalize()), others)
    }
}

/// Compares every published hash with the computed one. `Ok` names the strongest
/// published algorithm; `Err` the first mismatch as `(algorithm, expected, actual)`.
fn check_hashes(
    published: &[PublishedHash],
    sha256: &str,
    others: &[(HashAlgorithm, String)],
) -> Result<Option<HashAlgorithm>, (HashAlgorithm, String, String)> {
    let mut sorted: Vec<&PublishedHash> = published.iter().collect();
    sorted.sort_by_key(|h| strength(h.algorithm));
    for hash in &sorted {
        let actual = if hash.algorithm == HashAlgorithm::Sha256 {
            Some(sha256)
        } else {
            others
                .iter()
                .find(|(a, _)| *a == hash.algorithm)
                .map(|(_, hex)| hex.as_str())
        };
        // Every published algorithm is computed; a missing one is a mismatch.
        let actual = actual.unwrap_or_default();
        if actual != hash.hex {
            return Err((hash.algorithm, hash.hex.clone(), actual.to_owned()));
        }
    }
    Ok(sorted.first().map(|h| h.algorithm))
}

/// `Content-Range: bytes <start>-<end>/<total or *>` (RFC 9110 14.4).
pub(crate) fn parse_content_range(value: &str) -> Option<(u64, u64, Option<u64>)> {
    let rest = value.trim().strip_prefix("bytes")?.trim_start();
    let (range, total) = rest.split_once('/')?;
    let (start, end) = range.trim().split_once('-')?;
    let start: u64 = start.trim().parse().ok()?;
    let end: u64 = end.trim().parse().ok()?;
    let total = match total.trim() {
        "*" => None,
        t => Some(t.parse::<u64>().ok()?),
    };
    if end < start || total.is_some_and(|t| end >= t) {
        return None;
    }
    Some((start, end, total))
}

/// The validator a resume request sends as `If-Range`: a strong `ETag`, else
/// `Last-Modified`. Weak ETags cannot be used with `If-Range` (RFC 9110 13.1.5).
fn resume_validator(etag: Option<String>, last_modified: Option<String>) -> Option<String> {
    etag.filter(|e| !e.trim_start().starts_with("W/"))
        .or(last_modified)
}

/// Only the file name: the folders contain the Windows account name (ARCHITECTURE.md 16).
fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn file_error(path: &Path, e: &std::io::Error) -> NetError {
    let detail = if e.kind() == std::io::ErrorKind::StorageFull {
        "not enough disk space".to_owned()
    } else {
        e.to_string()
    };
    NetError::File {
        file: file_name(path),
        detail,
    }
}

/// What one attempt's failure allows.
enum Step {
    /// Try again after the backoff; the partial file stays for a resume.
    Retry {
        host: String,
        url: String,
        cause: String,
        status: Option<u16>,
        retry_after: Option<Duration>,
    },
    Fatal(NetError),
}

/// Everything that survives from one attempt to the next.
struct Progress<'a, P> {
    file: BufWriter<tokio::fs::File>,
    part: &'a Path,
    hashers: Hashers,
    published: &'a [PublishedHash],
    have: u64,
    /// `If-Range` value when the server supports resuming.
    resume: Option<String>,
    resumed: bool,
    reported: Option<u64>,
    on_progress: P,
}

impl<P: FnMut(DownloadProgress)> Progress<'_, P> {
    /// Drops what was written so far: the server sent the whole file again.
    async fn restart(&mut self) -> Result<(), NetError> {
        let part = self.part;
        self.file.flush().await.map_err(|e| file_error(part, &e))?;
        let inner = self.file.get_mut();
        inner.set_len(0).await.map_err(|e| file_error(part, &e))?;
        inner
            .seek(std::io::SeekFrom::Start(0))
            .await
            .map_err(|e| file_error(part, &e))?;
        self.hashers = Hashers::new(self.published);
        self.have = 0;
        self.reported = None;
        Ok(())
    }

    fn report(&mut self, total: Option<u64>, force: bool) {
        let due = match self.reported {
            None => true,
            Some(last) => self.have < last || self.have - last >= PROGRESS_STEP,
        };
        if force || due {
            self.reported = Some(self.have);
            (self.on_progress)(DownloadProgress {
                done_bytes: self.have,
                total_bytes: total,
            });
        }
    }
}

impl NetClient {
    /// Downloads one package (see the module documentation). `on_progress` gets the bytes
    /// written so far. On any error the `.part` file is removed and `dest` never appears.
    pub async fn download<P>(
        &self,
        request: DownloadRequest,
        on_progress: P,
    ) -> Result<Downloaded, NetError>
    where
        P: FnMut(DownloadProgress) + Send,
    {
        let part = part_path(&request.dest)?;
        let run = self.download_to_part(&request, &part, on_progress);
        let result = match request.deadline {
            Some(deadline) => tokio::time::timeout_at(deadline.into(), run)
                .await
                .unwrap_or(Err(NetError::DeadlineExceeded)),
            None => run.await,
        };
        if let Err(e) = &result {
            remove_part(&part, e).await;
        }
        result
    }

    /// [`NetClient::download`], ended early with `NetError::Cancelled` when `cancel`
    /// completes (ARCHITECTURE.md 17). The `.part` file is removed.
    pub async fn download_cancellable<P, C>(
        &self,
        request: DownloadRequest,
        on_progress: P,
        cancel: C,
    ) -> Result<Downloaded, NetError>
    where
        P: FnMut(DownloadProgress) + Send,
        C: std::future::Future<Output = ()>,
    {
        let part = part_path(&request.dest)?;
        // Refuse a leftover `.part` here too, so a cancel can only remove a file this call
        // created.
        refuse_existing(&request.dest, &part).await?;
        let result = tokio::select! {
            biased;
            () = cancel => Err(NetError::Cancelled),
            result = self.download(request, on_progress) => result,
        };
        if let Err(e @ NetError::Cancelled) = &result {
            tracing::info!(client = self.inner.config.label, "download cancelled");
            remove_part(&part, e).await;
        }
        result
    }

    async fn download_to_part<P>(
        &self,
        request: &DownloadRequest,
        part: &Path,
        on_progress: P,
    ) -> Result<Downloaded, NetError>
    where
        P: FnMut(DownloadProgress) + Send,
    {
        let label = self.inner.config.label;
        let first = self
            .normalize_url(request.url.clone(), HostPurpose::Download)
            .inspect_err(|e| tracing::warn!(client = label, error = %e, "download blocked"))?;
        let published = normalize_hashes(&request.hashes)?;
        let limit = request.max_bytes.min(DOWNLOAD_MAX_BYTES);
        if let Some(expected) = request.expected_size
            && expected > limit
        {
            return Err(NetError::TooLarge {
                url: redact_url(&first),
                limit,
            });
        }
        refuse_existing(&request.dest, part).await?;
        let file = tokio::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(part)
            .await
            .map_err(|e| file_error(part, &e))?;

        let started = Instant::now();
        let mut state = Progress {
            file: BufWriter::with_capacity(WRITE_BUFFER, file),
            part,
            hashers: Hashers::new(&published),
            published: &published,
            have: 0,
            resume: None,
            resumed: false,
            reported: None,
            on_progress,
        };
        let policy = self.inner.config.retry;
        let mut attempt = 0u32;
        loop {
            attempt += 1;
            match self
                .download_attempt(request, &first, attempt, limit, &mut state)
                .await
            {
                Ok(()) => break,
                Err(Step::Fatal(e)) => {
                    tracing::warn!(client = label, attempt, error = %e, "download failed");
                    return Err(e);
                }
                Err(Step::Retry {
                    host,
                    url,
                    cause,
                    status,
                    retry_after,
                }) => match decide_retry(&policy, attempt, retry_after, fastrand::f64()) {
                    RetryDecision::Retry(delay) => {
                        tracing::info!(
                            client = label,
                            host = %host,
                            attempt,
                            delay_ms = duration_ms(delay),
                            have = state.have,
                            resumable = state.resume.is_some(),
                            cause = %cause,
                            "retrying download"
                        );
                        self.inner.gates.push_back(&host, Instant::now() + delay);
                        tokio::time::sleep(delay).await;
                    }
                    RetryDecision::RetryAfterTooLong(retry_after) => {
                        return Err(NetError::RetryAfterTooLong {
                            url,
                            retry_after,
                            limit: policy.max_retry_after,
                        });
                    }
                    RetryDecision::Exhausted => {
                        return Err(match status {
                            Some(status) => NetError::Unavailable {
                                url,
                                status,
                                attempts: attempt,
                            },
                            None => NetError::Network {
                                url,
                                attempts: attempt,
                                detail: cause,
                            },
                        });
                    }
                },
            }
        }

        let Progress {
            mut file,
            hashers,
            have,
            resumed,
            ..
        } = state;
        file.flush().await.map_err(|e| file_error(part, &e))?;
        file.get_mut()
            .sync_all()
            .await
            .map_err(|e| file_error(part, &e))?;
        drop(file);

        let url = redact_url(&first);
        if let Some(expected) = request.expected_size
            && expected != have
        {
            return Err(NetError::SizeMismatch {
                url,
                expected,
                actual: have,
            });
        }
        let (sha256, others) = hashers.finish();
        let checked = check_hashes(&published, &sha256, &others).map_err(
            |(algorithm, expected, actual)| NetError::HashMismatch {
                url: url.clone(),
                algorithm,
                expected,
                actual,
            },
        )?;
        tokio::fs::rename(part, &request.dest)
            .await
            .map_err(|e| file_error(&request.dest, &e))?;
        tracing::info!(
            client = label,
            host = first.host_str().unwrap_or_default(),
            path = %log_path(&first),
            bytes = have,
            sha256 = %sha256,
            checked = ?checked,
            attempts = attempt,
            resumed,
            elapsed_ms = duration_ms(started.elapsed()),
            "download finished"
        );
        Ok(Downloaded {
            path: request.dest.clone(),
            size: have,
            sha256,
            checked,
            attempts: attempt,
            resumed,
        })
    }

    /// One attempt: the first URL and any redirect hops, then the body.
    async fn download_attempt<P>(
        &self,
        request: &DownloadRequest,
        first: &Url,
        attempt: u32,
        limit: u64,
        state: &mut Progress<'_, P>,
    ) -> Result<(), Step>
    where
        P: FnMut(DownloadProgress) + Send,
    {
        let rules = HopRules {
            allow: &self.inner.allow,
            rewrites: &self.inner.config.rewrites,
            purpose: HostPurpose::Download,
            max_redirects: self.inner.config.max_redirects,
            transport: self.inner.transport,
        };
        let mut url = first.clone();
        let mut hops: u8 = 0;
        loop {
            let host = url.host_str().unwrap_or_default().to_owned();
            let permit = self.inner.gates.acquire(&host).await.map_err(Step::Fatal)?;
            let span = tracing::info_span!(
                "net.request",
                client = self.inner.config.label,
                method = "GET",
                host = %host,
                path = %log_path(&url),
                attempt,
                hop = hops,
                status = field::Empty,
                bytes = field::Empty,
                elapsed_ms = field::Empty,
            );
            let outcome = self
                .exchange_download(request, &url, &host, limit, state)
                .instrument(span)
                .await;
            drop(permit);
            match outcome? {
                Exchange::Done => return Ok(()),
                Exchange::Redirect { status, location } => {
                    let hop = next_hop(&rules, &url, status, location.as_deref(), false, hops)
                        .map_err(Step::Fatal)?;
                    match hop {
                        Hop::Follow { url: next, .. } => {
                            tracing::debug!(
                                client = self.inner.config.label,
                                from_host = %host,
                                to_host = next.host_str().unwrap_or_default(),
                                to_path = %log_path(&next),
                                status,
                                "following redirect"
                            );
                            url = next;
                            hops += 1;
                        }
                        Hop::Final => {
                            return Err(Step::Fatal(NetError::Status {
                                url: redact_url(&url),
                                status,
                            }));
                        }
                    }
                }
            }
        }
    }

    /// One HTTP exchange of a download; runs inside the `net.request` span.
    async fn exchange_download<P>(
        &self,
        request: &DownloadRequest,
        url: &Url,
        host: &str,
        limit: u64,
        state: &mut Progress<'_, P>,
    ) -> Result<Exchange, Step>
    where
        P: FnMut(DownloadProgress) + Send,
    {
        let started = Instant::now();
        let span = tracing::Span::current();
        let retry =
            |cause: String, status: Option<u16>, retry_after: Option<Duration>| Step::Retry {
                host: host.to_owned(),
                url: redact_url(url),
                cause,
                status,
                retry_after,
            };

        let mut builder = self
            .inner
            .http
            .get(url.clone())
            .timeout(request.attempt_timeout);
        let ranged = state.have > 0 && state.resume.is_some();
        if ranged && let Some(validator) = &state.resume {
            builder = builder
                .header(RANGE, format!("bytes={}-", state.have))
                .header(IF_RANGE, validator.as_str());
        }
        let mut response = match builder.send().await {
            Ok(r) => r,
            Err(e) if e.is_builder() => {
                return Err(Step::Fatal(NetError::InvalidRequest(describe(e))));
            }
            Err(e) => {
                let detail = describe(e);
                span.record("elapsed_ms", duration_ms(started.elapsed()));
                tracing::info!(error = %detail, "http request failed");
                return Err(retry(detail, None, None));
            }
        };
        let status = response.status().as_u16();
        span.record("status", status);
        let headers = response.headers();
        if is_retryable_status(status) {
            let retry_after = header_string(headers, &RETRY_AFTER)
                .and_then(|v| parse_retry_after(&v, SystemTime::now()));
            tracing::info!(status, "http response");
            return Err(retry(format!("HTTP {status}"), Some(status), retry_after));
        }
        if crate::policy::is_redirect_status(status) {
            tracing::info!(status, "http response");
            return Ok(Exchange::Redirect {
                status,
                location: header_string(headers, &LOCATION),
            });
        }
        let accepts_ranges = header_string(headers, &ACCEPT_RANGES)
            .is_some_and(|v| v.trim().eq_ignore_ascii_case("bytes"));
        let validator = resume_validator(
            header_string(headers, &ETAG),
            header_string(headers, &LAST_MODIFIED),
        );
        let total = match status {
            200 => {
                if state.have > 0 {
                    tracing::info!(have = state.have, "server sent the whole file again");
                    state.restart().await.map_err(Step::Fatal)?;
                }
                state.resume = validator.filter(|_| accepts_ranges);
                response.content_length()
            }
            206 if ranged => {
                let range = header_string(headers, &CONTENT_RANGE)
                    .as_deref()
                    .and_then(parse_content_range);
                match range {
                    Some((start, _, total)) if start == state.have => {
                        state.resumed = true;
                        total
                    }
                    _ => {
                        // Not the range asked for: start over without `Range`.
                        state.resume = None;
                        return Err(retry(
                            "the server answered a resume with another range".into(),
                            None,
                            None,
                        ));
                    }
                }
            }
            _ => {
                tracing::info!(status, "http response");
                return Err(Step::Fatal(NetError::Status {
                    url: redact_url(url),
                    status,
                }));
            }
        };
        if let Some(total) = total {
            if total > limit {
                tracing::warn!(status, total, limit, "download over the size cap");
                return Err(Step::Fatal(NetError::TooLarge {
                    url: redact_url(url),
                    limit,
                }));
            }
            if let Some(expected) = request.expected_size
                && total != expected
            {
                return Err(Step::Fatal(NetError::SizeMismatch {
                    url: redact_url(url),
                    expected,
                    actual: total,
                }));
            }
        }
        state.report(total, true);

        let received_before = state.have;
        loop {
            let next = tokio::time::timeout(request.idle_timeout, response.chunk()).await;
            let chunk = match next {
                Err(_) => {
                    span.record("bytes", state.have - received_before);
                    return Err(retry(
                        format!("no data for {} s", request.idle_timeout.as_secs()),
                        None,
                        None,
                    ));
                }
                Ok(Err(e)) => {
                    let detail = describe(e);
                    span.record("bytes", state.have - received_before);
                    span.record("elapsed_ms", duration_ms(started.elapsed()));
                    tracing::info!(status, error = %detail, "http body read failed");
                    return Err(retry(detail, None, None));
                }
                Ok(Ok(None)) => break,
                Ok(Ok(Some(chunk))) => chunk,
            };
            if state.have.saturating_add(chunk.len() as u64) > limit {
                tracing::warn!(status, limit, "download over the size cap");
                return Err(Step::Fatal(NetError::TooLarge {
                    url: redact_url(url),
                    limit,
                }));
            }
            let part = state.part;
            state
                .file
                .write_all(&chunk)
                .await
                .map_err(|e| Step::Fatal(file_error(part, &e)))?;
            state.hashers.update(&chunk);
            state.have += chunk.len() as u64;
            state.report(total, false);
        }
        let received = state.have - received_before;
        span.record("bytes", received);
        span.record("elapsed_ms", duration_ms(started.elapsed()));
        if let Some(total) = total
            && state.have != total
        {
            tracing::info!(
                status,
                received,
                have = state.have,
                total,
                "body ended early"
            );
            return Err(retry(
                format!("the body ended after {} of {total} bytes", state.have),
                None,
                None,
            ));
        }
        state.report(total, true);
        tracing::info!(status, bytes = received, "http response");
        Ok(Exchange::Done)
    }
}

enum Exchange {
    Done,
    Redirect {
        status: u16,
        location: Option<String>,
    },
}

/// Neither the destination nor its `.part` file may exist: the app never overwrites.
async fn refuse_existing(dest: &Path, part: &Path) -> Result<(), NetError> {
    for path in [dest, part] {
        if tokio::fs::try_exists(path)
            .await
            .map_err(|e| file_error(path, &e))?
        {
            return Err(NetError::File {
                file: file_name(path),
                detail: "already exists".into(),
            });
        }
    }
    Ok(())
}

/// Removes the `.part` file after `error`, unless the error was that a file already
/// existed (which this download did not create).
async fn remove_part(part: &Path, error: &NetError) {
    if matches!(error, NetError::File { detail, .. } if detail == "already exists") {
        return;
    }
    match tokio::fs::remove_file(part).await {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => {
            tracing::warn!(file = %file_name(part), error = %e, "partial download not removed")
        }
    }
}

#[cfg(test)]
mod tests {
    use dm_core::error::{AppError, ErrorCode};

    use super::*;

    fn hash(algorithm: HashAlgorithm, hex: &str) -> PublishedHash {
        PublishedHash {
            algorithm,
            hex: hex.to_owned(),
        }
    }

    #[test]
    fn part_path_appends_to_the_file_name() {
        let part = part_path(Path::new(r"C:\work\job\0\package.cab")).unwrap();
        assert_eq!(part, Path::new(r"C:\work\job\0\package.cab.part"));
        assert!(part_path(Path::new("")).is_err());
    }

    #[test]
    fn published_hashes_are_validated_and_lowercased() {
        let sha256 = "AB".repeat(32);
        let out = normalize_hashes(&[
            hash(HashAlgorithm::Sha256, &sha256),
            hash(HashAlgorithm::Sha256, &sha256.to_ascii_lowercase()),
            hash(HashAlgorithm::Sha1, &"0".repeat(40)),
        ])
        .unwrap();
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].hex, "ab".repeat(32));
        for bad in [
            vec![hash(HashAlgorithm::Sha256, "abc")],
            vec![hash(HashAlgorithm::Md5, &"g".repeat(32))],
            vec![hash(HashAlgorithm::Sha512, &"0".repeat(64))],
            vec![
                hash(HashAlgorithm::Sha1, &"0".repeat(40)),
                hash(HashAlgorithm::Sha1, &"1".repeat(40)),
            ],
        ] {
            assert!(
                matches!(normalize_hashes(&bad), Err(NetError::InvalidRequest(_))),
                "{bad:?}"
            );
        }
    }

    /// Known answers for "abc" (FIPS 180-4 examples, RFC 1321).
    #[test]
    fn hashers_compute_every_published_algorithm() {
        let published = [
            hash(HashAlgorithm::Sha1, &"0".repeat(40)),
            hash(HashAlgorithm::Md5, &"0".repeat(32)),
            hash(HashAlgorithm::Sha512, &"0".repeat(128)),
        ];
        let mut h = Hashers::new(&published);
        h.update(b"a");
        h.update(b"bc");
        let (sha256, others) = h.finish();
        assert_eq!(
            sha256,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        let get = |a| others.iter().find(|(x, _)| *x == a).unwrap().1.clone();
        assert_eq!(
            get(HashAlgorithm::Sha1),
            "a9993e364706816aba3e25717850c26c9cd0d89d"
        );
        assert_eq!(get(HashAlgorithm::Md5), "900150983cd24fb0d6963f7d28e17f72");
        assert!(get(HashAlgorithm::Sha512).starts_with("ddaf35a193617aba"));
        // Only SHA-256 when nothing else is published.
        assert!(Hashers::new(&[]).finish().1.is_empty());
    }

    #[test]
    fn hash_checks_report_the_strongest_and_fail_on_any_mismatch() {
        let sha256 = "a".repeat(64);
        let sha1 = "b".repeat(40);
        let others = vec![(HashAlgorithm::Sha1, sha1.clone())];
        assert_eq!(check_hashes(&[], &sha256, &others), Ok(None));
        let both = [
            hash(HashAlgorithm::Sha1, &sha1),
            hash(HashAlgorithm::Sha256, &sha256),
        ];
        assert_eq!(
            check_hashes(&both, &sha256, &others),
            Ok(Some(HashAlgorithm::Sha256))
        );
        let only_sha1 = [hash(HashAlgorithm::Sha1, &sha1)];
        assert_eq!(
            check_hashes(&only_sha1, &sha256, &others),
            Ok(Some(HashAlgorithm::Sha1))
        );
        // A good SHA-256 does not excuse a bad SHA-1.
        let bad_sha1 = [
            hash(HashAlgorithm::Sha1, &"c".repeat(40)),
            hash(HashAlgorithm::Sha256, &sha256),
        ];
        let (algorithm, expected, actual) = check_hashes(&bad_sha1, &sha256, &others).unwrap_err();
        assert_eq!(algorithm, HashAlgorithm::Sha1);
        assert_eq!(expected, "c".repeat(40));
        assert_eq!(actual, sha1);
        // A published algorithm that was not computed never passes.
        let md5 = [hash(HashAlgorithm::Md5, &"d".repeat(32))];
        assert!(check_hashes(&md5, &sha256, &others).is_err());
    }

    #[test]
    fn content_ranges_parse_strictly() {
        assert_eq!(
            parse_content_range("bytes 100-199/1000"),
            Some((100, 199, Some(1000)))
        );
        assert_eq!(parse_content_range("bytes 0-0/*"), Some((0, 0, None)));
        for bad in [
            "",
            "bytes */1000",
            "bytes 200-100/1000",
            "bytes 0-1000/1000",
            "items 0-1/2",
            "bytes 0-x/2",
        ] {
            assert_eq!(parse_content_range(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn resume_uses_strong_etags_or_last_modified() {
        assert_eq!(
            resume_validator(Some("\"v1\"".into()), Some("date".into())),
            Some("\"v1\"".into())
        );
        assert_eq!(
            resume_validator(Some("W/\"v1\"".into()), Some("date".into())),
            Some("date".into())
        );
        assert_eq!(resume_validator(Some("W/\"v1\"".into()), None), None);
    }

    #[test]
    fn download_errors_map_to_security_blocks_or_transient_codes() {
        let code = |e: NetError| AppError::from(e).code;
        assert_eq!(
            code(NetError::HashMismatch {
                url: String::new(),
                algorithm: HashAlgorithm::Sha256,
                expected: String::new(),
                actual: String::new(),
            }),
            ErrorCode::HashMismatch
        );
        assert_eq!(
            code(NetError::SizeMismatch {
                url: String::new(),
                expected: 1,
                actual: 2
            }),
            ErrorCode::HashMismatch
        );
        assert_eq!(
            code(NetError::TooLarge {
                url: String::new(),
                limit: 1
            }),
            ErrorCode::PackageInvalid
        );
        assert!(ErrorCode::HashMismatch.is_security_block());
        let network = AppError::from(NetError::Network {
            url: String::new(),
            attempts: 4,
            detail: String::new(),
        });
        assert_eq!(network.code, ErrorCode::Network);
        assert!(network.retriable);
        assert_eq!(code(NetError::Cancelled), ErrorCode::Cancelled);
        assert_eq!(
            code(NetError::Status {
                url: String::new(),
                status: 404
            }),
            ErrorCode::SourceUnavailable
        );
    }
}
