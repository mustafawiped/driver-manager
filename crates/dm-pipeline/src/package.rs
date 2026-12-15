//! The app's checks on one downloaded or local driver package before anything reaches the
//! helper (ARCHITECTURE.md 11.2 steps 6 to 10, 12.1 step 2): INF sanity, the catalog and
//! its members through `PackageVerifier`, the ranking oracle on every present device, and
//! the exact file list with SHA-256 digests for `InstallOrder::files`.
//!
//! Everything here is blocking; jobs call it through `tokio::task::spawn_blocking`.

use dm_core::ts;
use std::{
    cmp::Ordering,
    fs, io,
    path::{Path, PathBuf},
};

use dm_core::{
    candidate::Verdict,
    device::{Device, InboxKind},
    error::{AppError, ErrorCode},
    helper_proto::FileDigest,
    ids::DeviceId,
    platform::{OracleMatch, PackageVerification, PackageVerifier, RankingOracle},
    rank::{self, SelectionKey},
};
use sha2::{Digest, Sha256};

use crate::{
    extract::{ExtractLimits, ExtractedFile, validate_relative_path},
    inf::{self, InfVersion},
    status::has_missing_driver,
};

/// At most this many INFs of one package are checked.
pub const MAX_INFS: usize = 64;
/// SetupAPI takes INF paths up to `MAX_PATH - 1` characters.
pub const MAX_INF_PATH: usize = 259;

pub(crate) fn invalid(detail: impl Into<String>) -> AppError {
    AppError::new(
        ErrorCode::PackageInvalid,
        ts!(tr: "Sürücü paketi geçerli değil, bu yüzden engellendi.", en: "The driver package is not valid, so it was blocked."),
    )
    .with_detail(detail)
}

/// Lowercase hex SHA-256 of a file, read in 1 MiB blocks.
pub fn sha256_file(path: &Path) -> io::Result<String> {
    let mut file = fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 1 << 20];
    loop {
        let n = io::Read::read(&mut file, &mut buffer)?;
        if n == 0 {
            break;
        }
        hasher.update(&buffer[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

/// The `.inf` files among the extracted ones, at most [`MAX_INFS`], as absolute paths.
pub(crate) fn find_infs(root: &Path, files: &[ExtractedFile]) -> Vec<PathBuf> {
    files
        .iter()
        .filter(|f| {
            Path::new(&f.path)
                .extension()
                .is_some_and(|x| x.eq_ignore_ascii_case("inf"))
        })
        .take(MAX_INFS)
        .map(|f| root.join(&f.path))
        .collect()
}

/// An INF that passed steps 6 to 9.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct VerifiedInf {
    pub version: InfVersion,
    pub verification: PackageVerification,
}

/// Step 6 on one INF: path length, `[Version]` sanity, and a `DriverVer` version (the
/// helper compares it with `InstallOrder::expected_version`).
pub(crate) fn sane_inf(path: &Path) -> Result<InfVersion, AppError> {
    if path.as_os_str().len() > MAX_INF_PATH {
        return Err(invalid("the INF path is longer than Windows accepts"));
    }
    let bytes = fs::read(path).map_err(|e| invalid(format!("read the INF: {e}")))?;
    let version = inf::parse_version(&inf::decode(&bytes));
    inf::check_sanity(&version).map_err(invalid)?;
    if version.version.is_none() {
        return Err(invalid("the INF's DriverVer has no version"));
    }
    Ok(version)
}

/// Steps 6 to 9 on each INF: those that pass, or the first refusal when none does.
pub(crate) fn verify_infs(
    verifier: &dyn PackageVerifier,
    infs: &[PathBuf],
    allow_attestation: bool,
) -> Result<Vec<VerifiedInf>, AppError> {
    let mut passed = Vec::new();
    let mut first_error = None;
    for path in infs {
        let checked = sane_inf(path).and_then(|version| {
            let verification = verifier
                .verify_driver_package(path, allow_attestation)
                .map_err(AppError::from)?;
            if !verification
                .catalog_signature
                .kind
                .acceptable_for_inf(allow_attestation)
            {
                return Err(AppError::new(
                    ErrorCode::SignatureUntrusted,
                    ts!(tr: "Sürücü paketi Windows'un kabul ettiği biçimde imzalanmamış, bu yüzden engellendi.", en: "The driver package is not signed in a way Windows accepts, so it was blocked."),
                )
                .with_detail(format!("{:?}", verification.catalog_signature.kind)));
            }
            Ok(VerifiedInf {
                version,
                verification,
            })
        });
        match checked {
            Ok(v) => passed.push(v),
            Err(e) => {
                tracing::info!(error = %e, "an INF of the package was refused");
                first_error.get_or_insert(e);
            }
        }
    }
    if passed.is_empty() {
        return Err(first_error.unwrap_or_else(|| invalid("the package contains no INF")));
    }
    Ok(passed)
}

fn key(m: &OracleMatch) -> SelectionKey {
    SelectionKey {
        rank: m.rank,
        date: m.date,
        version: m.version,
    }
}

/// The oracle's verdict for one device (10.2 item 3, the rule `matching` applies to a rank
/// Windows computed). `None` when the device has a working driver whose rank Windows did
/// not report, so the package cannot be compared. An unsigned rank is never an offer.
pub(crate) fn oracle_verdict(device: &Device, m: &OracleMatch) -> Option<Verdict> {
    if !m.rank.is_signed() {
        return Some(Verdict::LowerRank);
    }
    let installed = device.driver.as_ref();
    let installed_key = installed.and_then(|d| {
        d.rank.map(|rank| SelectionKey {
            rank,
            date: d.date,
            version: d.version,
        })
    });
    if has_missing_driver(device) {
        // A Basic Display adapter still has a rank, and Windows compares against it.
        let key_now = installed_key
            .filter(|_| installed.is_some_and(|d| d.inbox == Some(InboxKind::BasicDisplay)));
        return Some(rank::verdict(key_now.as_ref(), &key(m)));
    }
    installed_key.map(|k| rank::verdict(Some(&k), &key(m)))
}

/// How the package's INFs rank for the selected device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum TargetRank {
    /// The best signed match, and the index of its INF.
    Match {
        index: usize,
        found: OracleMatch,
    },
    /// Only unsigned matches (rank bits `0xF0000000`).
    Unsigned(OracleMatch),
    NoMatch,
}

/// Step 10 for the selected device over every verified INF: the INF Windows would pick.
pub(crate) fn rank_target(
    oracle: &dyn RankingOracle,
    device: &DeviceId,
    verified: &[VerifiedInf],
) -> Result<TargetRank, AppError> {
    let mut best: Option<(usize, OracleMatch)> = None;
    let mut unsigned = None;
    for (index, v) in verified.iter().enumerate() {
        let Some(found) = oracle.rank(device, &v.verification.inf_path)? else {
            continue;
        };
        if !found.rank.is_signed() {
            unsigned.get_or_insert(found);
            continue;
        }
        let better = best
            .as_ref()
            .is_none_or(|(_, b)| key(&found).preference(&key(b)) == Ordering::Less);
        if better {
            best = Some((index, found));
        }
    }
    Ok(match (best, unsigned) {
        (Some((index, found)), _) => TargetRank::Match { index, found },
        (None, Some(found)) => TargetRank::Unsigned(found),
        (None, None) => TargetRank::NoMatch,
    })
}

/// Step 10 on every other present device: those Windows would move to the package
/// (`DriverInstaller::install` updates every device the package matches better). A
/// present device the oracle cannot rank fails the whole check: it could be moved to the
/// package without the user having seen it. The helper ranks again on its own copy and
/// stops the item if the set grew (12.1 step 4).
pub(crate) fn affected_devices(
    oracle: &dyn RankingOracle,
    inf_path: &Path,
    target: &DeviceId,
    devices: &[Device],
) -> Result<Vec<DeviceId>, AppError> {
    let mut out = Vec::new();
    for device in devices {
        if !device.state.present || device.id.0.eq_ignore_ascii_case(&target.0) {
            continue;
        }
        match oracle.rank(&device.id, inf_path) {
            Ok(Some(found)) => {
                if oracle_verdict(device, &found).is_some_and(Verdict::is_offer) {
                    out.push(device.id.clone());
                }
            }
            Ok(None) => {}
            Err(e) => {
                tracing::warn!(device_id = %device.id.redacted(), error = %e, "oracle failed for a device");
                return Err(AppError::new(
                    ErrorCode::Platform,
                    ts!(tr: "Windows paketi bu bilgisayardaki her cihazla karşılaştıramadı, bu yüzden paket kullanılmadı.", en: "Windows could not compare the package with every device on this PC, so the package was not used."),
                )
                .with_detail(e.to_string()));
            }
        }
    }
    Ok(out)
}

/// `/`-separated form of a relative path that passes the path rules.
fn relative(path: &Path) -> Result<String, AppError> {
    let text = path
        .to_str()
        .ok_or_else(|| invalid("a file name is not valid Unicode"))?
        .replace('\\', "/");
    validate_relative_path(&text).map_err(invalid)?;
    Ok(text)
}

/// The order's view of a verified INF: its directory (`InstallOrder::source_dir`), the
/// INF relative to it, and every file to stage (the INF, its catalog and each referenced
/// file) with its SHA-256, without duplicates (compared without regard to case).
pub(crate) fn file_digests(
    v: &PackageVerification,
) -> Result<(PathBuf, String, Vec<FileDigest>), AppError> {
    let dir = v
        .inf_path
        .parent()
        .ok_or_else(|| invalid("the INF has no folder"))?
        .to_path_buf();
    let inf_name = v
        .inf_path
        .file_name()
        .map(PathBuf::from)
        .ok_or_else(|| invalid("the INF has no name"))?;
    let catalog = v
        .catalog_path
        .strip_prefix(&dir)
        .map_err(|_| invalid("the catalog is outside the INF's folder"))?
        .to_path_buf();
    let mut seen = std::collections::HashSet::new();
    let mut files = Vec::new();
    for rel in std::iter::once(inf_name.clone())
        .chain(std::iter::once(catalog))
        .chain(v.files.iter().cloned())
    {
        let path = relative(&rel)?;
        if !seen.insert(path.to_lowercase()) {
            continue;
        }
        let sha256 =
            sha256_file(&dir.join(&rel)).map_err(|e| invalid(format!("hash {path}: {e}")))?;
        files.push(FileDigest { path, sha256 });
    }
    Ok((dir, relative(&inf_name)?, files))
}

/// A Driver Store or local candidate (`InstallMethod::LocalPackage`): verifies the package
/// where it lies, copies the INF, its catalog and the files it references into `dest`
/// (which must not exist; each file created new, same caps as extraction), and returns
/// the copied INF. The copy is verified again like a download.
pub(crate) fn copy_local_package(
    verifier: &dyn PackageVerifier,
    inf_path: &Path,
    dest: &Path,
    allow_attestation: bool,
) -> Result<PathBuf, AppError> {
    if !inf_path.is_absolute()
        || !inf_path
            .extension()
            .is_some_and(|x| x.eq_ignore_ascii_case("inf"))
    {
        return Err(invalid("the local driver is not an INF path"));
    }
    let verification = verifier
        .verify_driver_package(inf_path, allow_attestation)
        .map_err(AppError::from)?;
    let (dir, inf_rel, files) = file_digests(&verification)?;
    let limits = ExtractLimits::default();
    if files.len() > limits.max_files {
        return Err(invalid("the package has more files than allowed"));
    }
    fs::create_dir(dest).map_err(|e| invalid(format!("create the work folder: {e}")))?;
    let mut total: u64 = 0;
    for file in &files {
        let segments = validate_relative_path(&file.path).map_err(invalid)?;
        let from = segments.iter().fold(dir.clone(), |p, s| p.join(s));
        let to = segments.iter().fold(dest.to_path_buf(), |p, s| p.join(s));
        if let Some(parent) = to.parent() {
            fs::create_dir_all(parent).map_err(|e| invalid(format!("create a folder: {e}")))?;
        }
        let mut input =
            fs::File::open(&from).map_err(|e| invalid(format!("open {}: {e}", file.path)))?;
        let mut output = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&to)
            .map_err(|e| invalid(format!("create {}: {e}", file.path)))?;
        let mut limited = io::Read::take(&mut input, limits.max_file_bytes + 1);
        let copied = io::copy(&mut limited, &mut output)
            .map_err(|e| invalid(format!("copy {}: {e}", file.path)))?;
        total = total.saturating_add(copied);
        if copied > limits.max_file_bytes || total > limits.max_total_bytes {
            return Err(invalid("the package is larger than allowed"));
        }
    }
    Ok(dest.join(inf_rel))
}

#[cfg(test)]
mod tests {
    use dm_core::{
        device::InstalledDriver, error::VerifyError, rank::DriverRank, signature::SignatureKind,
    };

    use super::*;
    use crate::{
        matching::tests::{date, nic, nic_on_realtek, version},
        persist::tests::temp_dir,
        testkit::{FakeOracle, FakeVerifier, SAMPLE_INF, signature, write_package},
    };

    fn found(rank: u32, d: (u16, u8, u8), v: &str) -> OracleMatch {
        OracleMatch {
            rank: DriverRank(rank),
            matched_id: "id".into(),
            version: Some(version(v)),
            date: Some(date(d.0, d.1, d.2)),
            provider: None,
        }
    }

    #[test]
    fn oracle_verdicts_follow_the_pnp_rule() {
        let d = nic_on_realtek(); // rank 0x00FF0001, 2025-07-09, 1168.26.50.2025
        assert_eq!(
            oracle_verdict(&d, &found(0x00FF_0000, (2020, 1, 1), "1.0.0.0")),
            Some(Verdict::BetterRank)
        );
        assert_eq!(
            oracle_verdict(&d, &found(0x00FF_0001, (2026, 1, 1), "1.0.0.0")),
            Some(Verdict::Newer)
        );
        assert_eq!(
            oracle_verdict(&d, &found(0x00FF_0002, (2026, 1, 1), "9.0.0.0")),
            Some(Verdict::LowerRank)
        );
        assert_eq!(
            oracle_verdict(&d, &found(0x8000_0000, (2026, 1, 1), "9.0.0.0")),
            Some(Verdict::LowerRank)
        );
        let mut unknown = nic_on_realtek();
        unknown.driver.as_mut().unwrap().rank = None;
        assert_eq!(
            oracle_verdict(&unknown, &found(0, (2026, 1, 1), "1.0.0.0")),
            None
        );
        let missing = crate::matching::tests::nic();
        let missing = crate::status::tests::with_problem(missing, 28);
        assert_eq!(
            oracle_verdict(&missing, &found(0x00FF_2000, (2026, 1, 1), "1.0.0.0")),
            Some(Verdict::FillsMissing)
        );
    }

    #[test]
    fn verifies_every_inf_and_picks_the_best_match() {
        let dir = temp_dir("package-pick");
        let a = write_package(&dir.join("a"), "a", SAMPLE_INF);
        let b = write_package(&dir.join("b"), "b", SAMPLE_INF);
        let bad = dir.join("bad.inf");
        fs::write(&bad, "[Version]\nSignature=$Windows 95$\n").unwrap();
        let verifier = FakeVerifier::default();
        let verified = verify_infs(&verifier, &[a.clone(), bad.clone(), b.clone()], false).unwrap();
        assert_eq!(verified.len(), 2);
        assert_eq!(
            verified[0].verification.files,
            vec![PathBuf::from("x64/a.sys")]
        );

        let device = nic_on_realtek();
        let oracle = FakeOracle::default()
            .with(
                &device.id,
                "a.inf",
                found(0x00FF_0001, (2026, 1, 1), "2.0.0.0"),
            )
            .with(
                &device.id,
                "b.inf",
                found(0x00FF_0000, (2025, 1, 1), "1.0.0.0"),
            );
        assert_eq!(
            rank_target(&oracle, &device.id, &verified).unwrap(),
            TargetRank::Match {
                index: 1,
                found: found(0x00FF_0000, (2025, 1, 1), "1.0.0.0")
            }
        );
        let unsigned = FakeOracle::default().with(
            &device.id,
            "a.inf",
            found(0x8000_0000, (2026, 1, 1), "1.0.0.0"),
        );
        assert!(matches!(
            rank_target(&unsigned, &device.id, &verified).unwrap(),
            TargetRank::Unsigned(_)
        ));
        assert_eq!(
            rank_target(&FakeOracle::default(), &device.id, &verified).unwrap(),
            TargetRank::NoMatch
        );

        // No INF passes: the first refusal is reported.
        let err = verify_infs(&verifier, &[bad], false).unwrap_err();
        assert_eq!(err.code, ErrorCode::PackageInvalid);
        let refusing = FakeVerifier {
            package_error: Some("untrusted".into()),
            ..FakeVerifier::default()
        };
        let err = verify_infs(&refusing, std::slice::from_ref(&a), false).unwrap_err();
        assert_eq!(err.code, ErrorCode::SignatureUntrusted);
        // Attestation is refused unless the policy allows it.
        let attested = FakeVerifier {
            catalog_kind: SignatureKind::Attestation,
            ..FakeVerifier::default()
        };
        assert_eq!(
            verify_infs(&attested, std::slice::from_ref(&a), false)
                .unwrap_err()
                .code,
            ErrorCode::SignatureUntrusted
        );
        assert!(verify_infs(&attested, &[a], true).is_ok());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn file_digests_list_each_file_once_with_its_hash() {
        let dir = temp_dir("package-digests");
        let inf = write_package(&dir, "a", SAMPLE_INF);
        let verification = FakeVerifier::default()
            .verify_driver_package(&inf, false)
            .unwrap();
        let (source_dir, inf_rel, files) = file_digests(&verification).unwrap();
        assert_eq!(source_dir, dir);
        assert_eq!(inf_rel, "a.inf");
        let paths: Vec<&str> = files.iter().map(|f| f.path.as_str()).collect();
        assert_eq!(paths, ["a.inf", "a.cat", "x64/a.sys"]);
        assert_eq!(
            files[2].sha256,
            sha256_file(&dir.join("x64").join("a.sys")).unwrap()
        );

        let outside = PackageVerification {
            catalog_path: dir.parent().unwrap().join("other.cat"),
            ..verification.clone()
        };
        assert_eq!(
            file_digests(&outside).unwrap_err().code,
            ErrorCode::PackageInvalid
        );
        let escaping = PackageVerification {
            files: vec![PathBuf::from("../evil.sys")],
            ..verification
        };
        assert_eq!(
            file_digests(&escaping).unwrap_err().code,
            ErrorCode::PackageInvalid
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn local_packages_are_copied_file_by_file() {
        let dir = temp_dir("package-local");
        let inf = write_package(&dir.join("store"), "a", SAMPLE_INF);
        fs::write(dir.join("store").join("unrelated.txt"), "not staged").unwrap();
        let dest = dir.join("x");
        let verifier = FakeVerifier::default();
        let copied = copy_local_package(&verifier, &inf, &dest, false).unwrap();
        assert_eq!(copied, dest.join("a.inf"));
        assert!(dest.join("x64").join("a.sys").exists());
        assert!(dest.join("a.cat").exists());
        assert!(!dest.join("unrelated.txt").exists());
        // The destination must be new, and the INF path absolute.
        assert!(copy_local_package(&verifier, &inf, &dest, false).is_err());
        assert!(copy_local_package(&verifier, Path::new("a.inf"), &dir.join("y"), false).is_err());
        let refusing = FakeVerifier {
            package_error: Some("bad".into()),
            ..FakeVerifier::default()
        };
        assert!(copy_local_package(&refusing, &inf, &dir.join("z"), false).is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn affected_devices_are_the_ones_the_package_would_take() {
        let dir = temp_dir("package-affected");
        let inf = write_package(&dir, "a", SAMPLE_INF);
        let target = nic_on_realtek();
        let mut better = nic_on_realtek();
        better.id = DeviceId::from(r"PCI\X\better");
        let mut worse = nic_on_realtek();
        worse.id = DeviceId::from(r"PCI\X\worse");
        let mut absent = nic_on_realtek();
        absent.id = DeviceId::from(r"PCI\X\absent");
        absent.state.present = false;
        let mut no_driver = nic();
        no_driver.id = DeviceId::from(r"PCI\X\nodriver");
        no_driver.driver = Some(InstalledDriver {
            rank: None,
            ..nic_on_realtek().driver.unwrap()
        });
        let oracle = FakeOracle::default()
            .with(&target.id, "a.inf", found(0, (2026, 1, 1), "1.0.0.0"))
            .with(&better.id, "a.inf", found(0, (2026, 1, 1), "1.0.0.0"))
            .with(
                &worse.id,
                "a.inf",
                found(0x00FF_2000, (2026, 1, 1), "1.0.0.0"),
            )
            .with(&absent.id, "a.inf", found(0, (2026, 1, 1), "1.0.0.0"))
            .with(&no_driver.id, "a.inf", found(0, (2026, 1, 1), "1.0.0.0"))
            .failing(&DeviceId::from(r"PCI\X\broken"));
        let mut broken = nic_on_realtek();
        broken.id = DeviceId::from(r"PCI\X\broken");
        let mut devices = vec![target.clone(), better.clone(), worse, absent, no_driver];
        assert_eq!(
            affected_devices(&oracle, &inf, &target.id, &devices).unwrap(),
            vec![better.id]
        );
        // A present device Windows cannot rank stops the check instead of being left out.
        devices.push(broken);
        let e = affected_devices(&oracle, &inf, &target.id, &devices).unwrap_err();
        assert_eq!(e.code, ErrorCode::Platform);
        let _ = (
            VerifyError::Malformed(String::new()),
            signature(SignatureKind::Whql),
        );
        let _ = fs::remove_dir_all(&dir);
    }
}
