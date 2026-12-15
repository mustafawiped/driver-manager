//! Builders and fakes shared by the unit tests.

use std::{
    path::PathBuf,
    sync::{Arc, Mutex, atomic::AtomicBool},
    time::{Duration, Instant},
};

use dm_core::{
    device::{DevNodeState, Device, DeviceCategory, InstalledDriver},
    ids::DeviceId,
    platform::Budget,
    source::{DeviceResult, SearchSink},
    system::{Arch, FormFactor, MemoryIntegrity, OemVendor, OsInfo, SystemInfo, UpdatePolicy},
};

/// A present, started device with the given IDs and no driver.
pub(crate) fn device(instance: &str, hardware_ids: &[&str], compatible_ids: &[&str]) -> Device {
    Device {
        id: DeviceId(instance.to_owned()),
        name: "Test device".to_owned(),
        manufacturer: Some("Realtek".to_owned()),
        class_name: Some("Net".to_owned()),
        class_description: Some("Network adapters".to_owned()),
        class_guid: None,
        category: DeviceCategory::Network,
        hardware_ids: hardware_ids.iter().map(|s| (*s).to_owned()).collect(),
        compatible_ids: compatible_ids.iter().map(|s| (*s).to_owned()).collect(),
        state: DevNodeState {
            present: true,
            started: true,
            disabled: false,
            problem: None,
            problem_status: None,
            hidden: false,
            raw_device_ok: false,
        },
        driver: None,
        location: None,
        parent: None,
    }
}

/// A third-party installed driver.
pub(crate) fn installed(inf_name: &str, rank: Option<u32>) -> InstalledDriver {
    InstalledDriver {
        inf_name: inf_name.to_owned(),
        inf_section: None,
        provider: Some("Realtek".to_owned()),
        version: "10.0.0.1".parse().ok(),
        date: dm_core::version::DriverDate::new(2020, 1, 1),
        description: None,
        matching_device_id: None,
        rank: rank.map(dm_core::rank::DriverRank),
        signature: None,
        inbox: None,
    }
}

pub(crate) fn system(manufacturer: Option<&str>, build: u32) -> SystemInfo {
    SystemInfo {
        manufacturer: manufacturer.map(str::to_owned),
        product_name: None,
        product_version: None,
        sku: None,
        family: None,
        baseboard_manufacturer: None,
        baseboard_product: None,
        bios_version: None,
        bios_release_date: None,
        chassis_type: None,
        form_factor: FormFactor::Desktop,
        oem: manufacturer.map_or(OemVendor::Other, OemVendor::from_manufacturer),
        os: OsInfo {
            product_name: "Windows 11 Pro".to_owned(),
            version: format!("10.0.{build}"),
            build,
            ubr: 1,
            display_version: Some("25H2".to_owned()),
            native_arch: Arch::X64,
            process_arch: Arch::X64,
        },
        policy: UpdatePolicy::default(),
        memory_integrity: MemoryIntegrity::Running,
        managed: false,
        read_only: false,
    }
}

pub(crate) fn budget() -> Budget {
    Budget::new(
        Arc::new(AtomicBool::new(false)),
        Instant::now() + Duration::from_secs(600),
    )
}

/// A sink that keeps what it is given.
#[derive(Default, Clone)]
pub(crate) struct VecSink(pub Arc<Mutex<Vec<DeviceResult>>>);

impl VecSink {
    pub(crate) fn results(&self) -> Vec<DeviceResult> {
        self.0.lock().unwrap().clone()
    }
}

impl SearchSink for VecSink {
    fn device_done(&mut self, result: DeviceResult) {
        self.0.lock().unwrap().push(result);
    }
}

/// A fresh, empty directory under the system temp directory, removed on drop.
pub(crate) struct TempDir(pub PathBuf);

impl TempDir {
    pub(crate) fn new(tag: &str) -> Self {
        static COUNTER: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("dm-sources-test-{tag}-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    pub(crate) fn path(&self) -> &std::path::Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A saved Catalog response.
pub(crate) fn fixture(name: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("catalog")
        .join(name);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// A saved vendor response (`tests/fixtures/<vendor>/<name>`), as bytes.
pub(crate) fn vendor_fixture(vendor: &str, name: &str) -> Vec<u8> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(vendor)
        .join(name);
    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// A cabinet with one MSZIP folder holding `files`, built in memory.
pub(crate) fn build_cab(files: &[(&str, &[u8])]) -> Vec<u8> {
    use std::io::Write;
    let mut builder = cab::CabinetBuilder::new();
    {
        let folder = builder.add_folder(cab::CompressionType::MsZip);
        for (name, _) in files {
            folder.add_file(*name);
        }
    }
    let mut writer = builder.build(std::io::Cursor::new(Vec::new())).unwrap();
    let mut i = 0;
    while let Some(mut file) = writer.next_file().unwrap() {
        file.write_all(files[i].1).unwrap();
        i += 1;
    }
    writer.finish().unwrap().into_inner()
}

/// A `PackageVerifier` that reports a fixed signer for every file.
pub(crate) struct FakeVerifier {
    signer: Option<String>,
}

impl FakeVerifier {
    pub(crate) fn signed_by(signer: &str) -> Self {
        Self {
            signer: Some(signer.to_owned()),
        }
    }

    /// Every file fails the Authenticode check.
    pub(crate) fn invalid() -> Self {
        Self { signer: None }
    }
}

impl dm_core::platform::PackageVerifier for FakeVerifier {
    fn verify_file(
        &self,
        path: &std::path::Path,
    ) -> Result<dm_core::signature::SignatureInfo, dm_core::error::VerifyError> {
        assert!(path.exists(), "the file is staged before the check");
        match &self.signer {
            Some(signer) => Ok(dm_core::signature::SignatureInfo {
                kind: dm_core::signature::SignatureKind::TrustedPublisher,
                signer: Some(signer.clone()),
                issuer: Some("DigiCert Trusted G4 Code Signing RSA4096 SHA384 2021 CA1".into()),
                cert_sha256: None,
                signed_at: None,
                ekus: vec![],
            }),
            None => Err(dm_core::error::VerifyError::SignatureInvalid {
                file: path.display().to_string(),
                detail: "TRUST_E_BAD_DIGEST".into(),
            }),
        }
    }

    fn verify_driver_package(
        &self,
        inf_path: &std::path::Path,
        _allow_attestation: bool,
    ) -> Result<dm_core::platform::PackageVerification, dm_core::error::VerifyError> {
        Err(dm_core::error::VerifyError::Malformed(format!(
            "not used by the sources: {}",
            inf_path.display()
        )))
    }
}

/// One canned answer of [`FakeFetch`].
#[derive(Clone)]
pub(crate) enum FakeReply {
    Body(Vec<u8>),
    NotFound,
    Fail,
}

/// A [`crate::vendor::MetaFetch`] over canned answers; it records every URL asked for.
/// URLs without an answer fail with `SourceError::Unavailable`.
pub(crate) struct FakeFetch {
    replies: Mutex<std::collections::HashMap<String, FakeReply>>,
    seen: Mutex<Vec<String>>,
    download_hosts: Vec<&'static str>,
}

impl FakeFetch {
    pub(crate) fn new(download_hosts: &[&'static str]) -> Self {
        Self {
            replies: Mutex::new(std::collections::HashMap::new()),
            seen: Mutex::new(Vec::new()),
            download_hosts: download_hosts.to_vec(),
        }
    }

    pub(crate) fn reply(self, url: &str, reply: FakeReply) -> Self {
        self.replies.lock().unwrap().insert(url.to_owned(), reply);
        self
    }

    pub(crate) fn seen(&self) -> Vec<String> {
        self.seen.lock().unwrap().clone()
    }
}

#[async_trait::async_trait]
impl crate::vendor::MetaFetch for FakeFetch {
    async fn get(
        &self,
        url: &str,
        _max_bytes: u64,
        budget: &Budget,
    ) -> Result<crate::vendor::Fetched, crate::vendor::FetchError> {
        if let Some(reason) = budget.stop_reason(Instant::now()) {
            return Err(crate::vendor::FetchError::Stopped(reason));
        }
        self.seen.lock().unwrap().push(url.to_owned());
        let reply = self.replies.lock().unwrap().get(url).cloned();
        match reply {
            Some(FakeReply::Body(b)) => Ok(crate::vendor::Fetched::Body(b)),
            Some(FakeReply::NotFound) => Ok(crate::vendor::Fetched::NotFound),
            Some(FakeReply::Fail) | None => Err(crate::vendor::FetchError::Source(
                dm_core::error::SourceError::Unavailable(format!("no canned answer for {url}")),
            )),
        }
    }

    fn normalize_download_url(&self, url: &str) -> Result<String, dm_core::error::SourceError> {
        let parsed =
            dm_net::Url::parse(url).map_err(|e| dm_core::error::SourceError::FormatChanged {
                context: "test",
                detail: e.to_string(),
            })?;
        let host = parsed.host_str().unwrap_or_default().to_owned();
        if parsed.scheme() == "https" && self.download_hosts.contains(&host.as_str()) {
            Ok(parsed.to_string())
        } else {
            Err(dm_core::error::SourceError::Blocked {
                url: url.to_owned(),
                reason: dm_core::error::BlockReason::HostNotAllowed,
            })
        }
    }
}

/// A budget whose cancel flag is already set.
pub(crate) fn cancelled_budget() -> Budget {
    Budget::new(
        Arc::new(AtomicBool::new(true)),
        Instant::now() + Duration::from_secs(600),
    )
}
