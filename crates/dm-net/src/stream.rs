//! Streamed responses ([`NetClient::send_stream`]): a JSON POST whose answer is read chunk
//! by chunk while it arrives, for the assistant's Messages API (D45, server-sent events).
//!
//! The same rules as every other request apply before anything is sent: the rewrite
//! table, then the allow-list check for the request's purpose (`https`, port 443, an
//! exact host). In addition:
//!
//! - no redirects: a 3xx answer is [`NetError::RedirectRefused`]. A request that carries a
//!   secret header must never be replayed to another URL;
//! - retries (the client's [`crate::RetryPolicy`]) happen only before any body byte was
//!   read: on a network failure, or on 408, 429 and 5xx, honouring `Retry-After` up to the
//!   policy's bound. When no retry is left, the last answer is returned as it is, so the
//!   caller can read its status and error body;
//! - a non-2xx answer is read whole, capped at [`STREAM_ERROR_BODY_MAX`] bytes; a 2xx
//!   answer is handed back as [`StreamResponse`], whose [`StreamResponse::chunk`] enforces
//!   an idle timeout between chunks, an overall deadline, the size cap and cancellation.

use std::{
    fmt,
    time::{Duration, Instant, SystemTime},
};

use dm_core::{error::BlockReason, ipc::HostPurpose};
use reqwest::header::RETRY_AFTER;
use tokio::sync::watch;
use tracing::{Instrument, field};
use url::Url;

use crate::{
    client::{NetClient, describe, duration_ms, header_string, log_path, with_extra_headers},
    error::{NetError, redact_url},
    policy::{
        RetryDecision, decide_retry, is_redirect_status, is_retryable_status, parse_retry_after,
    },
    request::Request,
};

/// Default longest wait for the response head and between two body chunks. The
/// Messages API sends `ping` events while the model works, so a quiet stream is a dead one.
pub const STREAM_IDLE_TIMEOUT: Duration = Duration::from_secs(120);

/// Default longest time for one streamed response, connect to the last byte.
pub const STREAM_MAX_DURATION: Duration = Duration::from_secs(20 * 60);

/// The most bytes read from a non-2xx answer.
pub const STREAM_ERROR_BODY_MAX: usize = 64 * 1024;

/// A cancel signal for [`NetClient::send_stream`]: the stream ends with
/// [`NetError::Cancelled`] once the value is `true` (or the sender is dropped). The same
/// kind of `tokio::sync::watch` flag the jobs use (ARCHITECTURE.md 17).
pub type CancelSignal = watch::Receiver<bool>;

/// Waits until `cancel` says stop. Never completes for a flag that stays `false`.
async fn cancelled(cancel: &mut CancelSignal) {
    if cancel.wait_for(|stop| *stop).await.is_err() {
        // The sender is gone: nobody can cancel any more, which counts as cancelled only
        // when the last value said so.
        if *cancel.borrow() {
            return;
        }
        std::future::pending::<()>().await;
    }
}

/// An answer to [`NetClient::send_stream`]: the final status and headers, then either
/// the body as chunks (2xx) or the capped error body (any other status).
pub struct StreamResponse {
    status: u16,
    url: Url,
    headers: Vec<(String, String)>,
    attempts: u32,
    error_body: Vec<u8>,
    body: Option<reqwest::Response>,
    cancel: CancelSignal,
    idle: Duration,
    deadline: Instant,
    limit: u64,
    received: u64,
    started: Instant,
    label: &'static str,
}

impl fmt::Debug for StreamResponse {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StreamResponse")
            .field("status", &self.status)
            .field("url", &redact_url(&self.url))
            .field("attempts", &self.attempts)
            .field("received", &self.received)
            .finish_non_exhaustive()
    }
}

impl StreamResponse {
    pub fn status(&self) -> u16 {
        self.status
    }

    /// 2xx: [`StreamResponse::chunk`] delivers the body.
    pub fn is_success(&self) -> bool {
        (200..300).contains(&self.status)
    }

    /// A response header, by case-insensitive name.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    /// Attempts it took, including the first.
    pub fn attempts(&self) -> u32 {
        self.attempts
    }

    /// The body of a non-2xx answer, at most [`STREAM_ERROR_BODY_MAX`] bytes. Empty for 2xx.
    pub fn error_body(&self) -> &[u8] {
        &self.error_body
    }

    /// The next body chunk; `Ok(None)` at the end of the body (and always for a non-2xx
    /// answer). Fails with `Cancelled` once the cancel signal is set, `Network` when no
    /// byte arrives within the idle timeout or the connection breaks, `DeadlineExceeded`
    /// after the overall time, and `TooLarge` past the size cap. Never retried: bytes
    /// were already consumed.
    pub async fn chunk(&mut self) -> Result<Option<Vec<u8>>, NetError> {
        let Some(body) = self.body.as_mut() else {
            return Ok(None);
        };
        if *self.cancel.borrow() {
            self.body = None;
            return Err(NetError::Cancelled);
        }
        let now = Instant::now();
        if now >= self.deadline {
            self.body = None;
            return Err(NetError::DeadlineExceeded);
        }
        let wait = self.idle.min(self.deadline - now);
        let idle_ended = wait == self.idle;
        let next = tokio::select! {
            biased;
            () = cancelled(&mut self.cancel) => None,
            next = tokio::time::timeout(wait, body.chunk()) => Some(next),
        };
        let Some(next) = next else {
            self.body = None;
            tracing::info!(client = self.label, "stream cancelled");
            return Err(NetError::Cancelled);
        };
        let result = match next {
            Err(_) if idle_ended => Err(NetError::Network {
                url: redact_url(&self.url),
                attempts: self.attempts,
                detail: format!("no data for {} s", self.idle.as_secs()),
            }),
            Err(_) => Err(NetError::DeadlineExceeded),
            Ok(Err(e)) => Err(NetError::Network {
                url: redact_url(&self.url),
                attempts: self.attempts,
                detail: describe(e),
            }),
            Ok(Ok(None)) => Ok(None),
            Ok(Ok(Some(bytes))) => {
                self.received = self.received.saturating_add(bytes.len() as u64);
                if self.received > self.limit {
                    Err(NetError::TooLarge {
                        url: redact_url(&self.url),
                        limit: self.limit,
                    })
                } else {
                    return Ok(Some(bytes.to_vec()));
                }
            }
        };
        self.body = None;
        match &result {
            Ok(_) => tracing::info!(
                client = self.label,
                bytes = self.received,
                elapsed_ms = duration_ms(self.started.elapsed()),
                "stream finished"
            ),
            Err(e) => tracing::info!(
                client = self.label,
                bytes = self.received,
                elapsed_ms = duration_ms(self.started.elapsed()),
                error = %e,
                "stream ended early"
            ),
        }
        result
    }
}

/// One attempt's outcome before the body is read.
enum Head {
    /// A final answer (2xx, or a status that is not retried).
    Done(reqwest::Response),
    /// Retryable: a status or a network failure, with the server's `Retry-After`.
    Retry {
        response: Option<reqwest::Response>,
        cause: String,
        retry_after: Option<Duration>,
    },
}

impl NetClient {
    /// Sends `request` (normally [`Request::post_json`] with
    /// `.purpose(HostPurpose::Assistant)`) and returns the answer as a stream. See the
    /// module documentation for the rules. `cancel` ends the request, a retry wait or the
    /// stream with [`NetError::Cancelled`] promptly.
    pub async fn send_stream(
        &self,
        request: Request,
        cancel: CancelSignal,
    ) -> Result<StreamResponse, NetError> {
        let label = self.inner.config.label;
        if request.purpose == HostPurpose::LinkOut {
            return Err(NetError::Blocked {
                url: redact_url(&request.url),
                reason: BlockReason::HostNotAllowed,
            });
        }
        let url = self
            .normalize_url(request.url.clone(), request.purpose)
            .inspect_err(|e| tracing::warn!(client = label, error = %e, "request blocked"))?;
        request.check_headers()?;
        let started = Instant::now();
        let total = request.timeout.unwrap_or(STREAM_MAX_DURATION);
        let idle = request.idle_timeout.unwrap_or(STREAM_IDLE_TIMEOUT);
        let limit = request
            .max_bytes
            .map_or(self.inner.config.max_body_bytes, |m| {
                m.min(self.inner.config.max_body_bytes)
            });
        let policy = self.inner.config.retry;
        let host = url.host_str().unwrap_or_default().to_owned();
        let mut cancel = cancel;
        let mut attempt = 0u32;
        loop {
            attempt += 1;
            if *cancel.borrow() {
                return Err(NetError::Cancelled);
            }
            let head = tokio::select! {
                biased;
                () = cancelled(&mut cancel) => {
                    tracing::info!(client = label, "request cancelled");
                    return Err(NetError::Cancelled);
                }
                head = self.stream_head(&request, &url, attempt, total, idle) => head?,
            };
            let response = match head {
                Head::Done(response) => response,
                Head::Retry {
                    response,
                    cause,
                    retry_after,
                } => match decide_retry(&policy, attempt, retry_after, fastrand::f64()) {
                    RetryDecision::Retry(delay) => {
                        tracing::info!(
                            client = label,
                            host = %host,
                            attempt,
                            delay_ms = duration_ms(delay),
                            cause = %cause,
                            "retrying request"
                        );
                        self.inner.gates.push_back(&host, Instant::now() + delay);
                        tokio::select! {
                            biased;
                            () = cancelled(&mut cancel) => return Err(NetError::Cancelled),
                            () = tokio::time::sleep(delay) => {}
                        }
                        continue;
                    }
                    RetryDecision::RetryAfterTooLong(_) | RetryDecision::Exhausted => {
                        match response {
                            // The caller reads the status and the error body.
                            Some(response) => response,
                            None => {
                                let e = NetError::Network {
                                    url: redact_url(&url),
                                    attempts: attempt,
                                    detail: cause,
                                };
                                tracing::warn!(client = label, attempt, error = %e, "request failed");
                                return Err(e);
                            }
                        }
                    }
                },
            };
            return self
                .finish_head(
                    response,
                    url,
                    attempt,
                    cancel,
                    idle,
                    started + total,
                    limit,
                    started,
                )
                .await;
        }
    }

    /// One attempt up to the response head.
    async fn stream_head(
        &self,
        request: &Request,
        url: &Url,
        attempt: u32,
        total: Duration,
        idle: Duration,
    ) -> Result<Head, NetError> {
        let host = url.host_str().unwrap_or_default().to_owned();
        let permit = self.inner.gates.acquire(&host).await?;
        let span = tracing::info_span!(
            "net.request",
            client = self.inner.config.label,
            method = if request.is_post() { "POST" } else { "GET" },
            host = %host,
            path = %log_path(url),
            attempt,
            hop = 0u8,
            status = field::Empty,
            bytes = field::Empty,
            elapsed_ms = field::Empty,
        );
        let started = Instant::now();
        let http = &self.inner.http;
        let mut builder = match &request.json {
            Some(json) => http
                .post(url.clone())
                .header(reqwest::header::CONTENT_TYPE, "application/json")
                .body(json.clone()),
            None => http.get(url.clone()),
        };
        if let Some(accept) = &request.accept {
            builder = builder.header(reqwest::header::ACCEPT, accept.as_str());
        }
        builder = with_extra_headers(builder, request).timeout(total);
        let sent = async {
            let result = tokio::time::timeout(idle, builder.send()).await;
            let span = tracing::Span::current();
            span.record("elapsed_ms", duration_ms(started.elapsed()));
            match result {
                Err(_) => {
                    let cause = format!("no response for {} s", idle.as_secs());
                    tracing::info!(error = %cause, "http request failed");
                    Ok(Head::Retry {
                        response: None,
                        cause,
                        retry_after: None,
                    })
                }
                Ok(Err(e)) if e.is_builder() => Err(NetError::InvalidRequest(describe(e))),
                Ok(Err(e)) => {
                    let cause = describe(e);
                    tracing::info!(error = %cause, "http request failed");
                    Ok(Head::Retry {
                        response: None,
                        cause,
                        retry_after: None,
                    })
                }
                Ok(Ok(response)) => {
                    let status = response.status().as_u16();
                    span.record("status", status);
                    tracing::info!(status, "http response head");
                    if is_retryable_status(status) {
                        let retry_after = header_string(response.headers(), &RETRY_AFTER)
                            .and_then(|v| parse_retry_after(&v, SystemTime::now()));
                        Ok(Head::Retry {
                            response: Some(response),
                            cause: format!("HTTP {status}"),
                            retry_after,
                        })
                    } else {
                        Ok(Head::Done(response))
                    }
                }
            }
        }
        .instrument(span)
        .await;
        drop(permit);
        sent
    }

    /// Turns the final head into a [`StreamResponse`]: refuses redirects, reads a non-2xx
    /// body (capped), or keeps a 2xx body for [`StreamResponse::chunk`].
    #[allow(clippy::too_many_arguments)]
    async fn finish_head(
        &self,
        mut response: reqwest::Response,
        url: Url,
        attempts: u32,
        cancel: CancelSignal,
        idle: Duration,
        deadline: Instant,
        limit: u64,
        started: Instant,
    ) -> Result<StreamResponse, NetError> {
        let label = self.inner.config.label;
        let status = response.status().as_u16();
        if is_redirect_status(status) || (300..400).contains(&status) {
            let e = NetError::RedirectRefused {
                url: redact_url(&url),
                status,
            };
            tracing::warn!(client = label, error = %e, "request failed");
            return Err(e);
        }
        let headers = response
            .headers()
            .iter()
            .filter(|(_, v)| !v.is_sensitive())
            .filter_map(|(k, v)| Some((k.as_str().to_owned(), v.to_str().ok()?.to_owned())))
            .collect();
        let mut out = StreamResponse {
            status,
            url,
            headers,
            attempts,
            error_body: Vec::new(),
            body: None,
            cancel,
            idle,
            deadline,
            limit,
            received: 0,
            started,
            label,
        };
        if out.is_success() {
            out.body = Some(response);
            return Ok(out);
        }
        // A non-2xx answer: read its (small) error body within the idle timeout.
        let read = async {
            while out.error_body.len() < STREAM_ERROR_BODY_MAX {
                match response.chunk().await {
                    Ok(Some(chunk)) => {
                        let room = STREAM_ERROR_BODY_MAX - out.error_body.len();
                        out.error_body
                            .extend_from_slice(&chunk[..chunk.len().min(room)]);
                    }
                    Ok(None) | Err(_) => break,
                }
            }
        };
        // A body that does not arrive in time is left out; the status still counts.
        let _ = tokio::time::timeout(idle, read).await;
        tracing::info!(
            client = label,
            status,
            bytes = out.error_body.len(),
            attempts,
            "http error response"
        );
        Ok(out)
    }
}
