//! FRAGILE: the three Catalog requests (ARCHITECTURE.md 9.2, [de facto]), behind a small
//! trait so that the adapter's flow is tested on saved responses without a network.
//!
//! - `GET https://www.catalog.update.microsoft.com/Search.aspx?q=<text>[&p=<page>]`
//!   (pages are 0-based; page 0 is sent without `p`);
//! - `GET .../ScopedViewInline.aspx?updateid=<guid>`;
//! - `POST .../DownloadDialog.aspx` with
//!   `updateIDs=[{"size":0,"updateID":"<guid>","uidInfo":"<guid>"}]`, redirects not
//!   followed (an unknown update ID answers HTTP 302).
//!
//! Every value is percent-encoded by `Url::parse_with_params` and the form encoder. The
//! Catalog's `8DDD0010` error page arrives as HTTP 200; the request's retry check flags it
//! so that `dm-net` retries it with backoff. Searches are paced, and wait out the Catalog's
//! limit on searches (`pace`).

use std::sync::Mutex;
use std::time::{Duration, Instant};

use async_trait::async_trait;
use dm_core::{error::SourceError, ipc::HostPurpose, platform::Budget, search::StopReason};
use dm_net::{NetClient, NetError, Request, Response, Url};

use super::pace::{MAX_THROTTLE_WAIT, SearchGate, next_cooldown};
use super::parse::MAX_PAGE_BYTES;
use crate::clock::until_stopped;

pub(crate) const CATALOG_ORIGIN: &str = "https://www.catalog.update.microsoft.com";

/// Why a fetch produced no page.
#[derive(Debug)]
pub(crate) enum FetchError {
    /// The budget stopped the request.
    Stopped(StopReason),
    Source(SourceError),
}

impl From<SourceError> for FetchError {
    fn from(e: SourceError) -> Self {
        Self::Source(e)
    }
}

/// The answer of `DownloadDialog.aspx`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum DownloadAnswer {
    /// HTTP 3xx: no public download for the update ID.
    Redirect,
    /// HTTP 200.
    Page(String),
    /// Any other final status.
    Status(u16),
}

#[async_trait]
pub(crate) trait CatalogFetch: Send + Sync {
    async fn search_page(
        &self,
        query_text: &str,
        page: u32,
        budget: &Budget,
    ) -> Result<String, FetchError>;

    async fn details_page(&self, update_id: &str, budget: &Budget) -> Result<String, FetchError>;

    async fn download_dialog(&self, update_id: &str) -> Result<DownloadAnswer, SourceError>;

    /// Rewrites and checks a package URL for `HostPurpose::Download`
    /// (`NetClient::normalize_url`), without fetching it.
    fn normalize_download_url(&self, url: &str) -> Result<String, SourceError>;
}

/// The network implementation.
pub(crate) struct NetFetch {
    client: NetClient,
    searches: Mutex<SearchGate>,
}

impl NetFetch {
    pub(crate) fn new(client: NetClient) -> Self {
        Self {
            client,
            searches: Mutex::new(SearchGate::default()),
        }
    }

    fn gate(&self) -> std::sync::MutexGuard<'_, SearchGate> {
        self.searches.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn url(path: &str, params: &[(&str, &str)]) -> Result<Url, SourceError> {
        Url::parse_with_params(&format!("{CATALOG_ORIGIN}/{path}"), params)
            .map_err(|e| SourceError::Unavailable(format!("cannot build a Catalog URL: {e}")))
    }

    fn page_request(url: Url) -> Request {
        Request::get(url)
            .max_bytes(MAX_PAGE_BYTES as u64)
            .accept("text/html")
            .retry_when(is_error_page)
    }

    async fn get_page(&self, url: Url, budget: &Budget) -> Result<String, FetchError> {
        self.send_page(Self::page_request(url), budget).await
    }

    async fn send_page(&self, request: Request, budget: &Budget) -> Result<String, FetchError> {
        if let Some(reason) = budget.stop_reason(std::time::Instant::now()) {
            return Err(FetchError::Stopped(reason));
        }
        let result = self
            .client
            .send_cancellable(request, async {
                until_stopped(budget).await;
            })
            .await;
        let response = match result {
            Ok(response) => response,
            Err(NetError::Cancelled) => {
                let reason = budget
                    .stop_reason(std::time::Instant::now())
                    .unwrap_or(StopReason::Cancelled);
                return Err(FetchError::Stopped(reason));
            }
            Err(e) => return Err(FetchError::Source(net_error(e))),
        };
        if response.status() != 200 {
            return Err(FetchError::Source(SourceError::Unavailable(format!(
                "the Microsoft Update Catalog answered HTTP {}",
                response.status()
            ))));
        }
        let text = response.text().map_err(net_error)?;
        Ok(text.to_owned())
    }
}

/// A page over the parser's size cap is a changed format, not a security block.
fn net_error(e: NetError) -> SourceError {
    match e {
        NetError::TooLarge { url, limit } => SourceError::FormatChanged {
            context: "Catalog page size",
            detail: format!("the page at `{url}` exceeds {limit} bytes"),
        },
        e => e.into(),
    }
}

fn is_error_page(response: &Response) -> bool {
    response.is_success() && contains(response.body(), b"8DDD0010")
}

/// Waits `wait`, or until the budget says stop.
async fn wait_or_stop(wait: Duration, budget: &Budget) -> Result<(), FetchError> {
    if wait.is_zero() {
        return Ok(());
    }
    tokio::select! {
        () = tokio::time::sleep(wait) => Ok(()),
        reason = until_stopped(budget) => Err(FetchError::Stopped(reason)),
    }
}

/// The search header with neither a result table nor the no-results text.
fn is_header_only(body: &[u8]) -> bool {
    contains(body, b"ctl00_catalogBody_searchString")
        && !contains(body, b"ctl00_catalogBody_updateMatches")
        && !contains(body, b"ctl00_catalogBody_noResultText")
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

/// `updateIDs=[{"size":0,"updateID":"<guid>","uidInfo":"<guid>"}]`.
pub(crate) fn download_form(update_id: &str) -> String {
    format!(r#"[{{"size":0,"updateID":"{update_id}","uidInfo":"{update_id}"}}]"#)
}

#[async_trait]
impl CatalogFetch for NetFetch {
    async fn search_page(
        &self,
        query_text: &str,
        page: u32,
        budget: &Budget,
    ) -> Result<String, FetchError> {
        let page_text = page.to_string();
        let mut params = vec![("q", query_text)];
        if page > 0 {
            params.push(("p", page_text.as_str()));
        }
        let url = Self::url("Search.aspx", &params)?;
        // A query with braces always gets the header-only page (no results, parse.rs); any
        // other query gets it while the Catalog limits searches: wait, then ask again.
        let braces = query_text.contains('{');
        let mut cooldown = None;
        let mut waited = Duration::ZERO;
        loop {
            let wait = self.gate().reserve(Instant::now());
            wait_or_stop(wait, budget).await?;
            let html = self
                .send_page(Self::page_request(url.clone()), budget)
                .await?;
            if braces || !is_header_only(html.as_bytes()) || waited >= MAX_THROTTLE_WAIT {
                return Ok(html);
            }
            let pause = next_cooldown(cooldown);
            cooldown = Some(pause);
            waited += pause;
            tracing::warn!(
                wait_s = pause.as_secs(),
                "the Catalog is limiting searches; waiting before asking again"
            );
            self.gate().hold(Instant::now(), pause);
        }
    }

    async fn details_page(&self, update_id: &str, budget: &Budget) -> Result<String, FetchError> {
        let url = Self::url("ScopedViewInline.aspx", &[("updateid", update_id)])?;
        self.get_page(url, budget).await
    }

    async fn download_dialog(&self, update_id: &str) -> Result<DownloadAnswer, SourceError> {
        let url = Self::url("DownloadDialog.aspx", &[])?;
        let request = Request::post_form(url, [("updateIDs", download_form(update_id))])
            .no_redirects()
            .max_bytes(MAX_PAGE_BYTES as u64)
            .accept("text/html")
            .retry_when(is_error_page);
        let response = self.client.send(request).await.map_err(net_error)?;
        Ok(match response.status() {
            200 => DownloadAnswer::Page(response.text().map_err(net_error)?.to_owned()),
            300..=399 => DownloadAnswer::Redirect,
            other => DownloadAnswer::Status(other),
        })
    }

    fn normalize_download_url(&self, url: &str) -> Result<String, SourceError> {
        let parsed = Url::parse(url).map_err(|e| SourceError::FormatChanged {
            context: "Catalog package URL",
            detail: format!("not a URL: {e}"),
        })?;
        self.client
            .normalize_url(parsed, HostPurpose::Download)
            .map(|u| u.to_string())
            .map_err(SourceError::from)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urls_are_percent_encoded() {
        let url = NetFetch::url(
            "Search.aspx",
            &[("q", r#"PCI\VEN_10EC&DEV_8168 "Windows 11""#), ("p", "1")],
        )
        .unwrap();
        assert_eq!(
            url.as_str(),
            "https://www.catalog.update.microsoft.com/Search.aspx?q=PCI%5CVEN_10EC%26DEV_8168+%22Windows+11%22&p=1"
        );
        let url = NetFetch::url(
            "ScopedViewInline.aspx",
            &[("updateid", "55e4c288-1590-4fed-b4c1-248ebd64da45")],
        )
        .unwrap();
        assert_eq!(
            url.as_str(),
            "https://www.catalog.update.microsoft.com/ScopedViewInline.aspx?updateid=55e4c288-1590-4fed-b4c1-248ebd64da45"
        );
    }

    #[test]
    fn the_download_form_matches_the_catalog_page() {
        assert_eq!(
            download_form("55e4c288-1590-4fed-b4c1-248ebd64da45"),
            r#"[{"size":0,"updateID":"55e4c288-1590-4fed-b4c1-248ebd64da45","uidInfo":"55e4c288-1590-4fed-b4c1-248ebd64da45"}]"#
        );
        assert!(contains(b"abc 8DDD0010 x", b"8DDD0010"));
        assert!(!contains(b"abc", b"8DDD0010"));
    }

    #[test]
    fn a_header_only_page_is_told_from_an_answer() {
        let header = br#"<span id="ctl00_catalogBody_searchString">"x"</span>"#;
        assert!(is_header_only(header));
        let results = [
            &header[..],
            br#"<table id="ctl00_catalogBody_updateMatches">"#,
        ]
        .concat();
        assert!(!is_header_only(&results));
        let none = [
            &header[..],
            br#"<span id="ctl00_catalogBody_noResultText">"#,
        ]
        .concat();
        assert!(!is_header_only(&none));
    }
}
