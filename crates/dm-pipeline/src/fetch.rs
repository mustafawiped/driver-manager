//! Package downloads for jobs (ARCHITECTURE.md 11.1, 11.2 steps 1 to 3).
//!
//! Jobs download through [`PackageDownloader`], so they run against a fake in tests. The
//! real one, [`NetDownloader`], uses `dm-net`: HTTPS only, every hop checked against the
//! source's own allow-list rows with `HostPurpose::Download`, the 4 GiB cap, a `.part`
//! file renamed after the size and hash checks, resume with `Range`, and SHA-256 computed
//! while streaming. One client per source, so a package URL can only reach the hosts of
//! the source that listed it.

use dm_core::ts;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use async_trait::async_trait;
use dm_core::{
    candidate::PackageRef,
    error::{AppError, ErrorCode},
    ids::SourceId,
    ipc::{AllowedHost, HostPurpose},
};
use dm_net::{AllowList, DownloadProgress, DownloadRequest, NetClient, NetConfig, Url};

/// One download.
pub struct DownloadJob<'a> {
    /// The source that found the candidate.
    pub source: SourceId,
    pub package: &'a PackageRef,
    /// `work\<job>\<item>\package.<ext>`; it must not exist yet.
    pub dest: &'a Path,
    pub cancel: Arc<AtomicBool>,
}

/// A finished download whose size and published hashes were checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DownloadedPackage {
    pub path: PathBuf,
    pub size: u64,
    /// Lowercase hex SHA-256 of the whole file.
    pub sha256: String,
}

#[async_trait]
pub trait PackageDownloader: Send + Sync {
    /// Downloads `job.package` to `job.dest`, reporting progress. `Cancelled` when
    /// `job.cancel` is set; no file is left behind on any error.
    async fn download(
        &self,
        job: DownloadJob<'_>,
        progress: &mut (dyn FnMut(DownloadProgress) + Send),
    ) -> Result<DownloadedPackage, AppError>;
}

/// The source whose download hosts serve a candidate's package. A Windows Update result's
/// package comes from the Microsoft Update Catalog lookup (ARCHITECTURE.md 9.2).
pub fn download_source(source: SourceId) -> SourceId {
    match source {
        SourceId::WindowsUpdate => SourceId::MicrosoftUpdateCatalog,
        other => other,
    }
}

/// [`PackageDownloader`] over `dm-net`.
pub struct NetDownloader {
    clients: HashMap<SourceId, NetClient>,
}

impl NetDownloader {
    /// One client per source that has `Download` rows in the compiled-in allow-list
    /// (`get_allowlist`'s rows). `config` applies to every client; its label becomes
    /// `"download"`.
    pub fn new(rows: &[AllowedHost], config: NetConfig) -> Result<Self, AppError> {
        let mut clients = HashMap::new();
        for source in SourceId::ALL {
            let has_download = rows
                .iter()
                .any(|r| r.source == Some(source) && r.purpose == HostPurpose::Download);
            if !has_download {
                continue;
            }
            let allow = AllowList::for_source(rows, source)?;
            let config = NetConfig {
                label: "download",
                ..config.clone()
            };
            clients.insert(source, NetClient::new(allow, config)?);
        }
        Ok(Self { clients })
    }

    /// The sources this downloader can fetch for.
    pub fn sources(&self) -> Vec<SourceId> {
        let mut out: Vec<SourceId> = self.clients.keys().copied().collect();
        out.sort();
        out
    }
}

/// Resolves when `flag` is set; checked every 100 ms.
async fn cancelled(flag: Arc<AtomicBool>) {
    while !flag.load(Ordering::SeqCst) {
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

#[async_trait]
impl PackageDownloader for NetDownloader {
    async fn download(
        &self,
        job: DownloadJob<'_>,
        progress: &mut (dyn FnMut(DownloadProgress) + Send),
    ) -> Result<DownloadedPackage, AppError> {
        let source = download_source(job.source);
        let client = self.clients.get(&source).ok_or_else(|| {
            AppError::new(
                ErrorCode::HostNotAllowed,
                ts!(tr: "Bu kaynağın, uygulamanın kullanabileceği bir indirme sunucusu yok.", en: "This source has no download server the app can use."),
            )
            .with_detail(format!("source {source:?}"))
        })?;
        let url = Url::parse(&job.package.url).map_err(|e| {
            AppError::new(
                ErrorCode::InsecureUrl,
                ts!(tr: "İndirme adresi geçerli değil.", en: "The download address is not valid."),
            )
            .with_detail(e.to_string())
        })?;
        let request = DownloadRequest::new(url, job.dest)
            .expected_size(job.package.size_bytes)
            .hashes(job.package.hashes.clone());
        let done = client
            .download_cancellable(request, &mut *progress, cancelled(job.cancel))
            .await?;
        Ok(DownloadedPackage {
            path: done.path,
            size: done.size,
            sha256: done.sha256,
        })
    }
}

#[cfg(test)]
mod tests {
    use dm_core::candidate::PackageFormat;

    use super::*;

    fn row(host: &str, source: SourceId, purpose: HostPurpose) -> AllowedHost {
        AllowedHost {
            host: host.into(),
            source: Some(source),
            purpose,
            verified: true,
        }
    }

    #[test]
    fn one_client_per_source_with_download_hosts() {
        let rows = [
            row(
                "catalog.s.download.windowsupdate.com",
                SourceId::MicrosoftUpdateCatalog,
                HostPurpose::Download,
            ),
            row(
                "www.catalog.update.microsoft.com",
                SourceId::MicrosoftUpdateCatalog,
                HostPurpose::Metadata,
            ),
            row("www.intel.com", SourceId::Intel, HostPurpose::Metadata),
            row(
                "downloadmirror.intel.com",
                SourceId::Intel,
                HostPurpose::Download,
            ),
            row("www.dell.com", SourceId::Dell, HostPurpose::Metadata),
        ];
        let d = NetDownloader::new(&rows, NetConfig::default()).unwrap();
        assert_eq!(
            d.sources(),
            [SourceId::MicrosoftUpdateCatalog, SourceId::Intel]
        );
        assert_eq!(
            download_source(SourceId::WindowsUpdate),
            SourceId::MicrosoftUpdateCatalog
        );
        assert_eq!(download_source(SourceId::Dell), SourceId::Dell);
    }

    #[tokio::test]
    async fn refuses_sources_without_hosts_and_plain_http_before_any_request() {
        let rows = [row(
            "downloadmirror.intel.com",
            SourceId::Intel,
            HostPurpose::Download,
        )];
        let d = NetDownloader::new(&rows, NetConfig::default()).unwrap();
        let dir = crate::persist::tests::temp_dir("fetch");
        std::fs::create_dir_all(&dir).unwrap();
        let dest = dir.join("package.cab");
        let package = |url: &str| PackageRef {
            url: url.into(),
            file_name: "a.cab".into(),
            size_bytes: None,
            hashes: Vec::new(),
            format: PackageFormat::Cab,
        };
        let job = |source, package| DownloadJob {
            source,
            package,
            dest: &dest,
            cancel: Arc::new(AtomicBool::new(false)),
        };
        let mut progress = |_: DownloadProgress| {};
        let p = package("https://downloadmirror.intel.com/a.cab");
        let err = d
            .download(job(SourceId::Dell, &p), &mut progress)
            .await
            .unwrap_err();
        assert_eq!(err.code, ErrorCode::HostNotAllowed);
        let p = package("http://downloadmirror.intel.com/a.cab");
        let err = d
            .download(job(SourceId::Intel, &p), &mut progress)
            .await
            .unwrap_err();
        assert_eq!(err.code, ErrorCode::InsecureUrl);
        let p = package("https://evil.example.com/a.cab");
        let err = d
            .download(job(SourceId::Intel, &p), &mut progress)
            .await
            .unwrap_err();
        assert_eq!(err.code, ErrorCode::HostNotAllowed);
        assert!(!dest.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
