//! The matching engine before download (ARCHITECTURE.md 10.2 to 10.6): screening and
//! provisional verdicts, definitive verdicts for drafts that carry the rank Windows
//! computed, the D23 and D34 hiding rules, de-duplication (10.4), the best candidate
//! (10.5), the status badge (10.6) and how far the search got (`CheckState`).
//!
//! Everything here is pure: one device, its drafts from every source, and its coverage
//! go in; the candidates, the `DeviceUpdate` and the no-driver explanation come out.

use std::{cmp::Ordering, collections::HashSet};

use dm_core::{
    candidate::{
        DriverCandidate, InstallMethod, MatchInfo, MatchKind, NotApplicableReason, Verdict,
    },
    device::{Device, DeviceStatus, InboxKind},
    ids::{CandidateId, DeviceId, SourceId},
    ipc::DeviceUpdate,
    plan::RiskFlag,
    rank::{self, DriverRank, MatchType, SelectionKey},
    search::{CheckState, CoverageState, NoDriverExplanation, SourceCoverage},
    source::{CandidateDraft, SourceDescriptor, TrustTier},
    system::{Arch, FormFactor, SystemInfo},
};

use crate::{explain, status::has_missing_driver};

/// What the Microsoft Update Catalog lookup of a Windows Update draft gave (ARCHITECTURE.md
/// 9.2). Set only on Windows Update drafts the pipeline tried to look up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WuLookup {
    /// `resolve_package` returned a package: the draft stays `InfPackage`.
    Resolved,
    /// `Ok(None)`: no public Catalog entry. The draft becomes `WindowsUpdateOnly`.
    NoPublicEntry,
    /// The Microsoft Update Catalog source is turned off: `WindowsUpdateOnly`.
    CatalogOff,
    /// The lookup failed, or the search stopped before it: the draft keeps `InfPackage`
    /// without a package, and a job resolves it again before download (Phase 4).
    Failed,
}

/// One draft as the pipeline keeps it: the source that found it and, for Windows Update
/// drafts, the Catalog lookup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourcedDraft {
    pub source: SourceDescriptor,
    pub draft: CandidateDraft,
    pub lookup: Option<WuLookup>,
}

/// A candidate with what only the backend keeps: the source's key (for a Driver Store
/// draft, how the source finds the INF again) and the other sources that found the same
/// driver (10.4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CandidateRecord {
    pub candidate: DriverCandidate,
    pub source_key: String,
    pub also_found_by: Vec<SourceId>,
}

/// Everything the search knows about one device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceOutcome {
    pub update: DeviceUpdate,
    /// Every candidate, the hidden ones included; offers first, in the order of 10.5.
    pub candidates: Vec<CandidateRecord>,
    /// One entry per source planned for the device, in `SourceId` order.
    pub coverage: Vec<SourceCoverage>,
    pub no_driver: Option<NoDriverExplanation>,
}

/// How a verdict was reached; the reasons are worded from it (10.7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Basis {
    /// 10.2 items 1 and 2, or the source screened it out.
    NotApplicable(NotApplicableReason),
    /// 10.2 item 3: `rank::verdict` on the rank Windows computed.
    WindowsRank,
    /// The rank Windows computed says the package is unsigned (10.3): never offered.
    UnsignedRank,
    /// 10.2 item 4.
    SameAsInstalled,
    /// 10.2 item 5.
    FillsMissing,
    /// 10.2 item 6.
    LowerMatch,
    /// The confident `VendorInstaller` estimate of 10.2.
    VendorConfident,
    /// 10.2 item 7.
    ToBeConfirmed,
}

/// The verdict for one draft, before hiding and reasons.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Judgement {
    pub verdict: Verdict,
    pub not_applicable: Option<NotApplicableReason>,
    pub basis: Basis,
}

/// INF classes that are not device drivers this app installs (D16, 10.2 item 1).
pub fn is_excluded_class(class: &str) -> bool {
    let class = class.trim();
    ["Firmware", "Extension", "SoftwareComponent"]
        .iter()
        .any(|c| class.eq_ignore_ascii_case(c))
}

/// Where `id` sits in the device's ID lists: a hardware ID first, then a compatible ID.
/// Device IDs compare as whole, case-insensitive strings.
pub fn locate_id(device: &Device, id: &str) -> Option<MatchInfo> {
    let find = |list: &[String]| list.iter().position(|x| x.eq_ignore_ascii_case(id.trim()));
    let (kind, index, list) = if let Some(i) = find(&device.hardware_ids) {
        (MatchKind::HardwareId, i, &device.hardware_ids)
    } else {
        let i = find(&device.compatible_ids)?;
        (MatchKind::CompatibleId, i, &device.compatible_ids)
    };
    Some(MatchInfo {
        id: list[index].clone(),
        kind,
        position: u16::try_from(index).unwrap_or(u16::MAX),
    })
}

/// The device ID a rank Windows computed says matched.
fn match_from_rank(device: &Device, rank: DriverRank) -> Option<MatchInfo> {
    let id = rank.matched_id(&device.hardware_ids, &device.compatible_ids)?;
    let kind = match rank.match_type() {
        MatchType::HardwareToHardware | MatchType::HardwareToCompatible => MatchKind::HardwareId,
        _ => MatchKind::CompatibleId,
    };
    Some(MatchInfo {
        id: id.to_owned(),
        kind,
        position: rank.device_id_index(),
    })
}

/// The rank estimate shown as `estimated_rank` (10.2): signed (`SS` 00), no
/// `FeatureScore` (`GG` FF), and the device's own ID matching an INF hardware ID at the
/// position found. A compatible-to-compatible match cannot be told apart before download.
pub fn estimate_rank(matched: &MatchInfo) -> DriverRank {
    let match_type: u32 = match matched.kind {
        MatchKind::HardwareId => 0,
        MatchKind::CompatibleId => 2,
    };
    DriverRank(0x00FF_0000 | (match_type << 12) | u32::from(matched.position.min(0xFFF)))
}

/// What the installed driver matched: from its rank when Windows reports one, else from
/// `matching_device_id`.
pub(crate) fn installed_match(device: &Device) -> Option<MatchInfo> {
    let driver = device.driver.as_ref()?;
    driver
        .rank
        .and_then(|r| match_from_rank(device, r))
        .or_else(|| {
            driver
                .matching_device_id
                .as_deref()
                .and_then(|id| locate_id(device, id))
        })
}

/// Hardware IDs before compatible IDs, then the most specific position first.
fn match_order(m: &MatchInfo) -> (u8, u16) {
    let kind = match m.kind {
        MatchKind::HardwareId => 0,
        MatchKind::CompatibleId => 1,
    };
    (kind, m.position)
}

/// The device has no working driver in the sense of 10.2 item 5 and `rank::verdict`.
fn no_working_driver(device: &Device) -> bool {
    has_missing_driver(device)
}

fn same_text(a: Option<&str>, b: Option<&str>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => a.trim().eq_ignore_ascii_case(b.trim()),
        _ => false,
    }
}

/// 10.2: the verdict for one draft before download, or the definitive one when the draft
/// carries the rank Windows computed.
pub(crate) fn judge(
    device: &Device,
    draft: &CandidateDraft,
    matched: Option<&MatchInfo>,
) -> Judgement {
    let not_applicable = |reason| Judgement {
        verdict: Verdict::NotApplicable,
        not_applicable: Some(reason),
        basis: Basis::NotApplicable(reason),
    };
    let judged = |verdict, basis| Judgement {
        verdict,
        not_applicable: None,
        basis,
    };

    // 1. Not a device driver (D16).
    if draft.inf_class.as_deref().is_some_and(is_excluded_class) {
        return not_applicable(NotApplicableReason::InfClass);
    }
    // 2. The source already knows it cannot apply; architecture; never-offered labels.
    if let Some(reason) = draft.screened_out {
        return not_applicable(reason);
    }
    if draft
        .arch
        .is_some_and(|a| !matches!(a, Arch::X64 | Arch::Unknown))
    {
        return not_applicable(NotApplicableReason::Architecture);
    }
    if draft.os_label_class.is_some_and(|c| c.is_never_offered()) {
        return not_applicable(NotApplicableReason::OsLabel);
    }

    let installed = device.driver.as_ref();
    let missing = no_working_driver(device);

    // 3. The rank Windows computed decides (Driver Store, 9.12).
    if let Some(candidate_rank) = draft.windows_rank {
        if !candidate_rank.is_signed() {
            return judged(Verdict::LowerRank, Basis::UnsignedRank);
        }
        let candidate = SelectionKey {
            rank: candidate_rank,
            date: draft.date,
            version: draft.version,
        };
        let installed_key = installed.and_then(|d| {
            d.rank.map(|rank| SelectionKey {
                rank,
                date: d.date,
                version: d.version,
            })
        });
        match (missing, installed_key) {
            (true, _) => {
                // `None` means no working driver. A Basic Display adapter still has a
                // rank, and Windows compares against it.
                let key = installed_key.filter(|_| {
                    installed.is_some_and(|d| d.inbox == Some(InboxKind::BasicDisplay))
                });
                return judged(rank::verdict(key.as_ref(), &candidate), Basis::WindowsRank);
            }
            (false, Some(key)) => {
                return judged(rank::verdict(Some(&key), &candidate), Basis::WindowsRank);
            }
            // The installed driver's rank is unknown: estimate like the other sources.
            (false, None) => {}
        }
    }

    // 4. The driver the device already uses.
    if let Some(driver) = installed {
        let same = same_text(draft.provider.as_deref(), driver.provider.as_deref())
            && draft.version.is_some()
            && draft.version == driver.version
            && draft.date.is_some()
            && draft.date == driver.date;
        if same {
            return judged(Verdict::Same, Basis::SameAsInstalled);
        }
    }

    // 5. No working driver: it would fill the gap (provisional).
    if missing {
        return judged(Verdict::FillsMissing, Basis::FillsMissing);
    }

    // 6. A worse estimated match that is not newer: Windows would keep the installed one.
    let installed_match = installed_match(device);
    let installed_date = installed.and_then(|d| d.date);
    if let (Some(candidate), Some(current)) = (matched, installed_match.as_ref()) {
        let order = match_order(candidate).cmp(&match_order(current));
        let not_newer = matches!((draft.date, installed_date), (Some(c), Some(i)) if c <= i);
        if order == Ordering::Greater && not_newer {
            return judged(Verdict::LowerRank, Basis::LowerMatch);
        }
        // The confident vendor-installer estimate (10.2, D5).
        if draft.install_method == InstallMethod::VendorInstaller {
            let newer = matches!((draft.date, installed_date), (Some(c), Some(i)) if c > i);
            if newer && order != Ordering::Greater {
                let verdict = if order == Ordering::Less {
                    Verdict::BetterRank
                } else {
                    Verdict::Newer
                };
                return judged(verdict, Basis::VendorConfident);
            }
        }
    }

    // 7. Everything else is to be confirmed.
    judged(Verdict::NeedsPackage, Basis::ToBeConfirmed)
}

/// Lower is preferred among sources of the same priority (10.5 item 3): at equal Windows
/// rank a package Windows Update offers (`OfficialApi`) wins over a Catalog-only one
/// (`FragileScrape`), as D34 asks.
fn tier_order(tier: TrustTier) -> u8 {
    match tier {
        TrustTier::OfficialApi => 0,
        TrustTier::OfficialCatalog => 1,
        TrustTier::FragileScrape => 2,
        TrustTier::LocalCopy => 3,
        TrustTier::LinkOnly => 4,
    }
}

/// 10.5 items 2 and 3: the Windows rule (rank, then newer date, then higher version), then
/// source priority, then trust tier. The version decides only when both are known: Windows
/// Update reports none, and "unknown" must not lose to a Catalog copy of the same driver.
fn preference(a: &Scored, b: &Scored) -> Ordering {
    let rank = |s: &Scored| s.candidate.estimated_rank.unwrap_or(DriverRank(u32::MAX));
    rank(a)
        .cmp(&rank(b))
        .then_with(|| b.candidate.date.cmp(&a.candidate.date))
        .then_with(|| match (a.candidate.version, b.candidate.version) {
            (Some(x), Some(y)) => y.cmp(&x),
            _ => Ordering::Equal,
        })
        .then_with(|| a.priority.cmp(&b.priority))
        .then_with(|| tier_order(a.candidate.trust).cmp(&tier_order(b.candidate.trust)))
        .then_with(|| a.candidate.id.cmp(&b.candidate.id))
}

/// A candidate while it is being built, with what ordering needs.
#[derive(Debug, Clone)]
pub(crate) struct Scored {
    pub candidate: DriverCandidate,
    pub priority: u8,
    pub source_name: &'static str,
    pub source_key: String,
    pub basis: Basis,
    pub lookup: Option<WuLookup>,
    pub also_found_by: Vec<(SourceId, &'static str)>,
}

/// A stable, opaque handle: FNV-1a over the device, the source and the source's key, so a
/// candidate keeps its ID while a search streams updates for its device.
pub fn candidate_id(device: &DeviceId, source: SourceId, source_key: &str) -> CandidateId {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let source = format!("{source:?}");
    for part in [
        device.0.to_ascii_uppercase().as_str(),
        source.as_str(),
        source_key,
    ] {
        for byte in part.bytes().chain([0u8]) {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    CandidateId(format!("c{hash:016x}"))
}

/// Builds the candidate for one draft (no reasons and no D23 hiding yet).
fn score(device: &Device, system: &SystemInfo, sourced: &SourcedDraft) -> Scored {
    let SourcedDraft {
        source,
        draft,
        lookup,
    } = sourced;
    let matched = draft
        .windows_rank
        .and_then(|r| match_from_rank(device, r))
        .or_else(|| {
            draft
                .matched_id
                .as_deref()
                .and_then(|id| locate_id(device, id))
        });
    let judgement = judge(device, draft, matched.as_ref());

    let mut risks = draft.risks.clone();
    let mut add = |flag: RiskFlag| {
        if !risks.contains(&flag) {
            risks.push(flag);
        }
    };
    if source.tier == TrustTier::FragileScrape {
        add(RiskFlag::FragileSource);
    }
    if draft.os_label_class.is_some_and(|c| c.is_legacy()) {
        add(RiskFlag::BuiltForOlderWindows);
    }
    // 10.5 item 4: chip-vendor drivers on portables and all-in-ones.
    if source.priority == 3
        && matches!(
            system.form_factor,
            FormFactor::Portable | FormFactor::AllInOne
        )
    {
        add(RiskFlag::ReplacesOemDriver);
    }

    let hidden =
        judgement.verdict == Verdict::NotApplicable || risks.contains(&RiskFlag::PossiblyWithdrawn);
    let estimated_rank = draft
        .windows_rank
        .or_else(|| matched.as_ref().map(estimate_rank));

    Scored {
        candidate: DriverCandidate {
            id: candidate_id(&device.id, source.id, &draft.source_key),
            device_id: device.id.clone(),
            source: source.id,
            trust: source.tier,
            title: draft.title.clone(),
            provider: draft.provider.clone(),
            version: draft.version,
            date: draft.date,
            matched,
            os_applicability: draft.os_applicability.clone(),
            arch: draft.arch,
            inf_class: draft.inf_class.clone(),
            optional: draft.optional,
            package: draft.package.clone(),
            install_method: draft.install_method,
            signature: draft.expected_signature,
            estimated_rank,
            verdict: judgement.verdict,
            risks,
            reasons: Vec::new(),
            not_applicable: judgement.not_applicable,
            os_label_class: draft.os_label_class,
            hidden_by_default: hidden,
            data_as_of: draft.data_as_of.clone(),
            checked_at: None,
        },
        priority: source.priority,
        source_name: source.name,
        source_key: draft.source_key.clone(),
        basis: judgement.basis,
        lookup: *lookup,
        also_found_by: Vec::new(),
    }
}

/// 10.4: the same package (SHA-256), or the same provider, version, date and matched ID.
fn same_driver(a: &DriverCandidate, b: &DriverCandidate) -> bool {
    let sha256 = |c: &DriverCandidate| {
        c.package.as_ref().and_then(|p| {
            p.hashes
                .iter()
                .find(|h| h.algorithm == dm_core::candidate::HashAlgorithm::Sha256)
                .map(|h| h.hex.to_ascii_lowercase())
        })
    };
    if let (Some(x), Some(y)) = (sha256(a), sha256(b)) {
        return x == y;
    }
    same_text(a.provider.as_deref(), b.provider.as_deref())
        && a.version.is_some()
        && a.version == b.version
        && a.date.is_some()
        && a.date == b.date
        && same_text(
            a.matched.as_ref().map(|m| m.id.as_str()),
            b.matched.as_ref().map(|m| m.id.as_str()),
        )
}

/// 10.4: merges duplicates for one device. The merged candidate keeps the
/// highest-priority source (then the higher trust tier) and lists the others. A
/// `NotApplicable` draft merges only with another `NotApplicable` one, so that evidence
/// is never folded into an applicable candidate.
fn dedupe(mut scored: Vec<Scored>) -> Vec<Scored> {
    scored.sort_by(|a, b| {
        a.priority
            .cmp(&b.priority)
            .then_with(|| tier_order(a.candidate.trust).cmp(&tier_order(b.candidate.trust)))
            .then_with(|| a.candidate.id.cmp(&b.candidate.id))
    });
    let mut kept: Vec<Scored> = Vec::new();
    for item in scored {
        let applicable = item.candidate.verdict != Verdict::NotApplicable;
        let twin = kept.iter_mut().find(|k| {
            k.candidate.source != item.candidate.source
                && (k.candidate.verdict != Verdict::NotApplicable) == applicable
                && same_driver(&k.candidate, &item.candidate)
        });
        match twin {
            Some(primary) => {
                let also = (item.candidate.source, item.source_name);
                if !primary.also_found_by.contains(&also) {
                    primary.also_found_by.push(also);
                }
            }
            None => kept.push(item),
        }
    }
    kept
}

/// The badge after a search (10.6), in its precedence order.
pub fn status_after_search(
    device: &Device,
    status_before: DeviceStatus,
    candidates: &[DriverCandidate],
    check: CheckState,
) -> DeviceStatus {
    if status_before == DeviceStatus::NoDriverNeeded {
        return DeviceStatus::NoDriverNeeded;
    }
    if candidates.iter().any(DriverCandidate::counts_as_update) {
        return DeviceStatus::UpdateAvailable;
    }
    if has_missing_driver(device) {
        return DeviceStatus::MissingDriver;
    }
    let open = candidates
        .iter()
        .any(|c| !c.hidden_by_default && (c.verdict.is_offer() || c.verdict.is_pending()));
    if check == CheckState::Complete && !open {
        DeviceStatus::UpToDate
    } else {
        DeviceStatus::Unknown
    }
}

/// Judges every draft for one device and derives its candidates, badge, check state, best
/// candidate and no-driver explanation. `coverage` holds one entry per source planned for
/// the device; an empty list means no source covers it (`CheckState::LeftOut`).
pub fn evaluate_device(
    device: &Device,
    status_before: DeviceStatus,
    system: &SystemInfo,
    drafts: &[SourcedDraft],
    mut coverage: Vec<SourceCoverage>,
) -> DeviceOutcome {
    coverage.sort_by_key(|c| c.source);
    let check = CheckState::from_coverage(&coverage);

    // One draft per source and key (a Windows Update update can list several entries for
    // one device); the first, most specific one wins.
    let mut seen = HashSet::new();
    let scored: Vec<Scored> = drafts
        .iter()
        .filter(|d| seen.insert((d.source.id, d.draft.source_key.to_ascii_lowercase())))
        .map(|d| score(device, system, d))
        .collect();
    let mut scored = dedupe(scored);

    // D23: a candidate built for older Windows is listed by default only when no
    // unflagged candidate for the device is an offer.
    let unflagged_offer = scored.iter().any(|s| {
        s.candidate.verdict.is_offer()
            && !s.candidate.hidden_by_default
            && !s.candidate.risks.contains(&RiskFlag::BuiltForOlderWindows)
    });
    if unflagged_offer {
        for s in &mut scored {
            if s.candidate.risks.contains(&RiskFlag::BuiltForOlderWindows) {
                s.candidate.hidden_by_default = true;
            }
        }
    }

    for s in &mut scored {
        s.candidate.reasons = explain::reasons(device, s);
    }

    // Offers first, then the other listed candidates, then the hidden ones; each group in
    // the order of 10.5.
    let group = |s: &Scored| {
        if s.candidate.hidden_by_default {
            2
        } else if s.candidate.verdict.is_offer() {
            0
        } else {
            1
        }
    };
    scored.sort_by(|a, b| group(a).cmp(&group(b)).then_with(|| preference(a, b)));

    let best = scored
        .iter()
        .filter(|s| s.candidate.can_be_best())
        .min_by(|a, b| preference(a, b))
        .map(|s| &s.candidate);
    let candidates: Vec<DriverCandidate> = scored.iter().map(|s| s.candidate.clone()).collect();
    let status = status_after_search(device, status_before, &candidates, check);
    let no_driver = explain::no_driver(device, &scored, check);

    let update = DeviceUpdate {
        device_id: device.id.clone(),
        status,
        check,
        no_driver_reason: no_driver.as_ref().map(|n| n.reason),
        best_candidate: best.map(|c| c.id.clone()),
        best_candidate_installable: best.is_some_and(DriverCandidate::is_installable),
    };
    let candidates = scored
        .into_iter()
        .map(|s| CandidateRecord {
            candidate: s.candidate,
            source_key: s.source_key,
            also_found_by: s.also_found_by.into_iter().map(|(id, _)| id).collect(),
        })
        .collect();
    DeviceOutcome {
        update,
        candidates,
        coverage,
        no_driver,
    }
}

/// A coverage entry for a planned source that has not reached the device yet.
pub fn not_reached(source: SourceId) -> SourceCoverage {
    SourceCoverage {
        too_many_results: false,
        source,
        state: CoverageState::NotReached,
        results: 0,
        queries: Vec::new(),
        checked_at: None,
        data_as_of: None,
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use dm_core::{
        candidate::{HashAlgorithm, OsLabelClass, PackageFormat, PackageRef, PublishedHash},
        device::InstalledDriver,
        search::NoDriverReason,
        signature::SignatureKind,
        system::{MemoryIntegrity, OemVendor, OsInfo, UpdatePolicy},
        version::{DriverDate, DriverVersion},
    };

    use super::*;
    use crate::status::tests::{device, set_inbox, with_problem};

    pub(crate) const WU: SourceDescriptor = SourceDescriptor {
        id: SourceId::WindowsUpdate,
        name: "Windows Update",
        tier: TrustTier::OfficialApi,
        priority: 1,
        sends: dm_core::lang::Text::same(""),
    };
    pub(crate) const CATALOG: SourceDescriptor = SourceDescriptor {
        id: SourceId::MicrosoftUpdateCatalog,
        name: "Microsoft Update Catalog",
        tier: TrustTier::FragileScrape,
        priority: 1,
        sends: dm_core::lang::Text::same(""),
    };
    pub(crate) const STORE: SourceDescriptor = SourceDescriptor {
        id: SourceId::DriverStore,
        name: "Driver Store",
        tier: TrustTier::LocalCopy,
        priority: 4,
        sends: dm_core::lang::Text::same(""),
    };
    const INTEL: SourceDescriptor = SourceDescriptor {
        id: SourceId::Intel,
        name: "Intel",
        tier: TrustTier::OfficialCatalog,
        priority: 3,
        sends: dm_core::lang::Text::same(""),
    };

    pub(crate) const HW0: &str = r"PCI\VEN_10EC&DEV_8168&SUBSYS_13B91462&REV_15";
    const HW1: &str = r"PCI\VEN_10EC&DEV_8168&SUBSYS_13B91462";
    const HW2: &str = r"PCI\VEN_10EC&DEV_8168";
    const CC0: &str = r"PCI\VEN_10EC&CC_020000";

    pub(crate) fn system() -> SystemInfo {
        SystemInfo {
            manufacturer: Some("Micro-Star International Co., Ltd.".into()),
            product_name: None,
            product_version: None,
            sku: None,
            family: None,
            baseboard_manufacturer: None,
            baseboard_product: None,
            bios_version: None,
            bios_release_date: None,
            chassis_type: Some(3),
            form_factor: FormFactor::Desktop,
            oem: OemVendor::Msi,
            os: OsInfo {
                product_name: "Windows 11 Pro".into(),
                version: "10.0.26200".into(),
                build: 26_200,
                ubr: 7000,
                display_version: Some("25H2".into()),
                native_arch: Arch::X64,
                process_arch: Arch::X64,
            },
            policy: UpdatePolicy::default(),
            memory_integrity: MemoryIntegrity::Running,
            managed: false,
            read_only: false,
        }
    }

    pub(crate) fn date(y: u16, m: u8, d: u8) -> DriverDate {
        DriverDate::new(y, m, d).unwrap()
    }

    pub(crate) fn version(v: &str) -> DriverVersion {
        v.parse().unwrap()
    }

    /// A Realtek NIC with its IDs.
    pub(crate) fn nic() -> Device {
        let mut d = device(
            r"PCI\VEN_10EC&DEV_8168&SUBSYS_13B91462&REV_15\4&1&0&00E4",
            "Net",
        );
        d.hardware_ids = vec![HW0.into(), HW1.into(), HW2.into()];
        d.compatible_ids = vec![CC0.into(), r"PCI\CC_0200".into()];
        d
    }

    /// The NIC on Realtek's own driver, matched on the most specific hardware ID.
    pub(crate) fn nic_on_realtek() -> Device {
        let mut d = nic();
        d.driver = Some(InstalledDriver {
            inf_name: "oem12.inf".into(),
            inf_section: Some("RTL8168.ndi".into()),
            provider: Some("Realtek".into()),
            version: Some(version("1168.26.50.2025")),
            date: Some(date(2025, 7, 9)),
            description: None,
            matching_device_id: Some(HW1.into()),
            rank: Some(DriverRank(0x00FF_0001)),
            signature: None,
            inbox: None,
        });
        d
    }

    pub(crate) fn draft(key: &str) -> CandidateDraft {
        CandidateDraft {
            device_id: nic().id,
            source_key: key.into(),
            title: format!("Driver {key}"),
            provider: Some("Realtek".into()),
            version: None,
            date: None,
            matched_id: None,
            os_applicability: None,
            arch: Some(Arch::X64),
            inf_class: Some("Net".into()),
            optional: false,
            package: None,
            install_method: InstallMethod::InfPackage,
            expected_signature: SignatureKind::Whql,
            risks: Vec::new(),
            os_label_class: None,
            screened_out: None,
            windows_rank: None,
            data_as_of: Some("2026-12-13T10:00:00Z".into()),
        }
    }

    pub(crate) fn sourced(source: SourceDescriptor, draft: CandidateDraft) -> SourcedDraft {
        SourcedDraft {
            source,
            draft,
            lookup: None,
        }
    }

    pub(crate) fn complete(source: SourceId) -> SourceCoverage {
        SourceCoverage {
            too_many_results: false,
            state: CoverageState::Complete,
            results: 1,
            checked_at: Some("2026-12-13T10:00:00Z".into()),
            ..not_reached(source)
        }
    }

    fn evaluate(device: &Device, drafts: Vec<SourcedDraft>) -> DeviceOutcome {
        let before = crate::status::status_before_search(device, &Default::default());
        evaluate_device(
            device,
            before,
            &system(),
            &drafts,
            vec![
                complete(SourceId::WindowsUpdate),
                complete(SourceId::MicrosoftUpdateCatalog),
            ],
        )
    }

    fn only(outcome: &DeviceOutcome) -> &DriverCandidate {
        assert_eq!(outcome.candidates.len(), 1, "{:#?}", outcome.candidates);
        &outcome.candidates[0].candidate
    }

    fn catalog_same_version() -> CandidateDraft {
        CandidateDraft {
            title: "Realtek Net Driver Update (1168.26.50.2025)".into(),
            version: Some(version("1168.26.50.2025")),
            date: Some(date(2025, 7, 9)),
            matched_id: Some(HW0.into()),
            os_label_class: Some(OsLabelClass::Current),
            risks: vec![RiskFlag::NotOfferedByWindowsUpdate],
            ..draft("3b36bbbe-5d87-4d6b-bb1b-9b7e226d24cb")
        }
    }

    #[test]
    fn excluded_classes_architecture_labels_and_source_screens_are_not_applicable() {
        let cases = [
            (
                CandidateDraft {
                    inf_class: Some("firmware".into()),
                    ..draft("fw")
                },
                NotApplicableReason::InfClass,
            ),
            (
                CandidateDraft {
                    inf_class: Some("SoftwareComponent".into()),
                    ..draft("swc")
                },
                NotApplicableReason::InfClass,
            ),
            (
                CandidateDraft {
                    arch: Some(Arch::X86),
                    ..draft("x86")
                },
                NotApplicableReason::Architecture,
            ),
            (
                CandidateDraft {
                    os_label_class: Some(OsLabelClass::PreVista),
                    ..draft("xp")
                },
                NotApplicableReason::OsLabel,
            ),
            (
                CandidateDraft {
                    screened_out: Some(NotApplicableReason::DetailsGate),
                    ..draft("gate")
                },
                NotApplicableReason::DetailsGate,
            ),
        ];
        for (d, reason) in cases {
            let outcome = evaluate(&nic_on_realtek(), vec![sourced(CATALOG, d)]);
            let c = only(&outcome);
            assert_eq!(c.verdict, Verdict::NotApplicable);
            assert_eq!(c.not_applicable, Some(reason));
            assert!(c.hidden_by_default);
            assert!(!c.reasons.is_empty());
        }
    }

    #[test]
    fn legacy_labels_only_flag_and_never_exclude() {
        let outcome = evaluate(
            &nic_on_realtek(),
            vec![sourced(
                CATALOG,
                CandidateDraft {
                    os_label_class: Some(OsLabelClass::Legacy7),
                    ..draft("win7")
                },
            )],
        );
        let c = only(&outcome);
        assert_ne!(c.verdict, Verdict::NotApplicable);
        assert!(c.risks.contains(&RiskFlag::BuiltForOlderWindows));
        assert!(c.risks.contains(&RiskFlag::FragileSource));
    }

    #[test]
    fn same_provider_version_and_date_is_same_and_not_an_update() {
        let outcome = evaluate(
            &nic_on_realtek(),
            vec![sourced(CATALOG, catalog_same_version())],
        );
        let c = only(&outcome);
        assert_eq!(c.verdict, Verdict::Same);
        assert!(!c.counts_as_update());
        assert_eq!(outcome.update.status, DeviceStatus::UpToDate);
        assert_eq!(outcome.update.best_candidate, None);
        assert_eq!(
            c.matched,
            Some(MatchInfo {
                id: HW0.into(),
                kind: MatchKind::HardwareId,
                position: 0
            })
        );
        assert_eq!(c.estimated_rank, Some(DriverRank(0x00FF_0000)));
    }

    #[test]
    fn missing_drivers_get_fills_missing_and_basic_display_too() {
        let missing = with_problem(nic(), 28);
        let outcome = evaluate(&missing, vec![sourced(CATALOG, catalog_same_version())]);
        assert_eq!(only(&outcome).verdict, Verdict::FillsMissing);
        assert_eq!(outcome.update.status, DeviceStatus::UpdateAvailable);
        assert!(outcome.update.best_candidate_installable);

        let mut gpu = device(r"PCI\VEN_8086&DEV_0166\3&1", "Display");
        gpu.hardware_ids = vec![r"PCI\VEN_8086&DEV_0166".into()];
        gpu.driver = Some(InstalledDriver {
            inf_name: "display.inf".into(),
            inf_section: Some("MSBDA".into()),
            provider: Some("Microsoft".into()),
            version: None,
            date: None,
            description: None,
            matching_device_id: None,
            rank: Some(DriverRank(0x00FF_2001)),
            signature: None,
            inbox: None,
        });
        let gpu = set_inbox(gpu, false);
        let outcome = evaluate(
            &gpu,
            vec![sourced(
                WU,
                CandidateDraft {
                    matched_id: Some(r"PCI\VEN_8086&DEV_0166".into()),
                    ..draft("intel-gfx")
                },
            )],
        );
        assert_eq!(only(&outcome).verdict, Verdict::FillsMissing);
    }

    #[test]
    fn a_worse_match_that_is_not_newer_is_lower_rank_and_otherwise_to_be_confirmed() {
        let installed = nic_on_realtek(); // matched HW1, dated 2025-07-09
        let worse = CandidateDraft {
            matched_id: Some(HW2.into()),
            date: Some(date(2024, 1, 1)),
            ..draft("worse")
        };
        let outcome = evaluate(&installed, vec![sourced(CATALOG, worse.clone())]);
        assert_eq!(only(&outcome).verdict, Verdict::LowerRank);
        assert!(
            only(&outcome).reasons[0]
                .text
                .starts_with("Windows kurulu sürücüyü tutar")
        );

        // Newer: to be confirmed, never an offer and never best.
        let newer = CandidateDraft {
            date: Some(date(2026, 1, 1)),
            ..worse
        };
        let outcome = evaluate(&installed, vec![sourced(CATALOG, newer)]);
        let c = only(&outcome);
        assert_eq!(c.verdict, Verdict::NeedsPackage);
        assert!(c.is_checkable());
        assert_eq!(outcome.update.status, DeviceStatus::Unknown);
        assert_eq!(outcome.update.best_candidate, None);
    }

    #[test]
    fn vendor_installers_are_offered_only_on_a_confident_estimate() {
        let installed = nic_on_realtek();
        let vendor = |matched: &str, d: DriverDate| CandidateDraft {
            install_method: InstallMethod::VendorInstaller,
            matched_id: Some(matched.into()),
            date: Some(d),
            ..draft(matched)
        };
        let better = evaluate(
            &installed,
            vec![sourced(INTEL, vendor(HW0, date(2026, 1, 1)))],
        );
        assert_eq!(only(&better).verdict, Verdict::BetterRank);
        let same_match = evaluate(
            &installed,
            vec![sourced(INTEL, vendor(HW1, date(2026, 1, 1)))],
        );
        assert_eq!(only(&same_match).verdict, Verdict::Newer);
        let not_newer = evaluate(
            &installed,
            vec![sourced(INTEL, vendor(HW0, date(2025, 7, 9)))],
        );
        let c = only(&not_newer);
        assert_eq!(c.verdict, Verdict::NeedsPackage);
        assert!(!c.is_checkable());
    }

    #[test]
    fn driver_store_ranks_are_definitive() {
        let mut generic = nic();
        generic.driver = Some(InstalledDriver {
            inf_name: "net1ic64.inf".into(),
            inf_section: None,
            provider: Some("Microsoft".into()),
            version: Some(version("10.0.26100.1")),
            date: Some(date(2006, 6, 21)),
            description: None,
            matching_device_id: Some(CC0.into()),
            rank: Some(DriverRank(0x00FF_2000)),
            signature: None,
            inbox: None,
        });
        let generic = set_inbox(generic, false);
        let store = CandidateDraft {
            windows_rank: Some(DriverRank(0x00FF_0001)),
            version: Some(version("1168.26.50.2025")),
            date: Some(date(2025, 7, 9)),
            ..draft(r"oem12.inf")
        };
        let outcome = evaluate(&generic, vec![sourced(STORE, store.clone())]);
        let c = only(&outcome);
        assert_eq!(c.verdict, Verdict::BetterRank);
        assert_eq!(c.estimated_rank, Some(DriverRank(0x00FF_0001)));
        assert_eq!(c.matched.as_ref().unwrap().id, HW1);
        assert!(c.reasons.iter().any(|r| r.text
            == "Windows bunu kurulu sürücüden daha iyi sıralıyor: hardware ID eşleşmesi, kurulu sürücünün compatible ID eşleşmesinden üstündür."));
        assert_eq!(outcome.update.best_candidate, Some(c.id.clone()));

        // An unsigned rank is never offered, even to a device without a driver.
        let unsigned = CandidateDraft {
            windows_rank: Some(DriverRank(0x8000_0001)),
            ..store
        };
        let outcome = evaluate(&with_problem(nic(), 28), vec![sourced(STORE, unsigned)]);
        assert!(!only(&outcome).verdict.is_offer());
    }

    #[test]
    fn windows_update_wins_at_equal_rank_and_duplicates_merge() {
        let missing = with_problem(nic(), 28);
        let wu = CandidateDraft {
            matched_id: Some(HW0.into()),
            date: Some(date(2025, 7, 9)),
            package: Some(PackageRef {
                url: "https://catalog.s.download.windowsupdate.com/x.cab".into(),
                file_name: "x.cab".into(),
                size_bytes: None,
                hashes: vec![],
                format: PackageFormat::Cab,
            }),
            ..draft("wu-update")
        };
        let catalog = CandidateDraft {
            version: Some(version("1168.26.50.2025")),
            ..CandidateDraft {
                source_key: "catalog-row".into(),
                ..wu.clone()
            }
        };
        let outcome = evaluate(
            &missing,
            vec![sourced(CATALOG, catalog), sourced(WU, wu.clone())],
        );
        assert_eq!(outcome.candidates.len(), 2);
        let best = outcome.update.best_candidate.clone().unwrap();
        assert_eq!(
            best,
            candidate_id(&missing.id, SourceId::WindowsUpdate, "wu-update")
        );
        assert_eq!(outcome.candidates[0].candidate.id, best);

        // The same package from two sources merges into the higher-priority source.
        let hashed = |key: &str| CandidateDraft {
            package: Some(PackageRef {
                hashes: vec![PublishedHash {
                    algorithm: HashAlgorithm::Sha256,
                    hex: "AB".repeat(32),
                }],
                ..wu.package.clone().unwrap()
            }),
            ..CandidateDraft {
                source_key: key.into(),
                ..wu.clone()
            }
        };
        let outcome = evaluate(
            &missing,
            vec![sourced(CATALOG, hashed("row")), sourced(WU, hashed("upd"))],
        );
        let record = &outcome.candidates;
        assert_eq!(record.len(), 1);
        assert_eq!(record[0].candidate.source, SourceId::WindowsUpdate);
        assert_eq!(record[0].also_found_by, [SourceId::MicrosoftUpdateCatalog]);
        assert!(
            record[0]
                .candidate
                .reasons
                .iter()
                .any(|r| r.text == "Bunu bulan diğer kaynaklar: Microsoft Update Catalog.")
        );
    }

    #[test]
    fn older_windows_candidates_hide_behind_an_unflagged_offer_and_are_never_best() {
        let missing = with_problem(nic(), 28);
        let legacy = CandidateDraft {
            os_label_class: Some(OsLabelClass::Legacy81),
            date: Some(date(2015, 1, 1)),
            ..draft("legacy")
        };
        let alone = evaluate(&missing, vec![sourced(CATALOG, legacy.clone())]);
        let c = only(&alone);
        assert!(c.verdict.is_offer() && !c.hidden_by_default && !c.can_be_best());
        assert_eq!(alone.update.best_candidate, None);
        assert_eq!(alone.update.status, DeviceStatus::MissingDriver);
        assert!(c.reasons.iter().any(|r| {
            r.text
                .starts_with(crate::explain::built_for_older_windows())
        }));

        let current = CandidateDraft {
            os_label_class: Some(OsLabelClass::Current),
            ..draft("current")
        };
        let both = evaluate(
            &missing,
            vec![sourced(CATALOG, legacy), sourced(CATALOG, current)],
        );
        let legacy = both
            .candidates
            .iter()
            .find(|r| r.source_key == "legacy")
            .unwrap();
        assert!(legacy.candidate.hidden_by_default);
        assert_eq!(both.update.status, DeviceStatus::UpdateAvailable);
    }

    #[test]
    fn possibly_withdrawn_copies_are_hidden() {
        let missing = with_problem(nic(), 28);
        let outcome = evaluate(
            &missing,
            vec![sourced(
                CATALOG,
                CandidateDraft {
                    risks: vec![RiskFlag::PossiblyWithdrawn],
                    ..draft("pulled")
                },
            )],
        );
        let c = only(&outcome);
        assert!(c.hidden_by_default && !c.counts_as_update());
        assert!(
            c.reasons[0]
                .text
                .contains("Microsoft sürücüyü geri çekmiş olabilir")
        );
        assert_eq!(outcome.update.status, DeviceStatus::MissingDriver);
        let no_driver = outcome.no_driver.unwrap();
        assert_eq!(no_driver.reason, NoDriverReason::NoOfficialSource);
        assert_eq!(
            no_driver.evidence[0].step,
            dm_core::search::ScreenStep::PossiblyWithdrawn
        );
    }

    #[test]
    fn chip_vendor_drivers_on_portables_are_never_best() {
        let missing = with_problem(nic(), 28);
        let mut laptop = system();
        laptop.form_factor = FormFactor::Portable;
        let outcome = evaluate_device(
            &missing,
            DeviceStatus::MissingDriver,
            &laptop,
            &[sourced(INTEL, draft("intel"))],
            vec![complete(SourceId::Intel)],
        );
        let c = only(&outcome);
        assert!(c.risks.contains(&RiskFlag::ReplacesOemDriver));
        assert!(c.counts_as_update() && !c.can_be_best());
        assert_eq!(outcome.update.status, DeviceStatus::UpdateAvailable);
        assert_eq!(outcome.update.best_candidate, None);
    }

    #[test]
    fn windows_update_only_offers_count_but_are_not_installable() {
        let missing = with_problem(nic(), 28);
        let outcome = evaluate(
            &missing,
            vec![SourcedDraft {
                source: WU,
                draft: CandidateDraft {
                    install_method: InstallMethod::WindowsUpdateOnly,
                    ..draft("wu-only")
                },
                lookup: Some(WuLookup::NoPublicEntry),
            }],
        );
        let c = only(&outcome);
        assert!(c.counts_as_update() && !c.is_installable());
        assert_eq!(outcome.update.status, DeviceStatus::UpdateAvailable);
        assert_eq!(outcome.update.best_candidate, Some(c.id.clone()));
        assert!(!outcome.update.best_candidate_installable);
    }

    #[test]
    fn badges_follow_the_check_state() {
        let installed = nic_on_realtek();
        let partial = evaluate_device(
            &installed,
            DeviceStatus::Unknown,
            &system(),
            &[],
            vec![
                complete(SourceId::WindowsUpdate),
                not_reached(SourceId::MicrosoftUpdateCatalog),
            ],
        );
        // Only the Catalog is still to ask: no "up to date" mark until it has.
        assert_eq!(partial.update.check, CheckState::CatalogPending);
        assert_eq!(partial.update.status, DeviceStatus::Unknown);
        let left_out = evaluate_device(&installed, DeviceStatus::Unknown, &system(), &[], vec![]);
        assert_eq!(left_out.update.check, CheckState::LeftOut);
        assert_eq!(left_out.update.status, DeviceStatus::Unknown);
        let done = evaluate_device(
            &installed,
            DeviceStatus::Unknown,
            &system(),
            &[],
            vec![complete(SourceId::WindowsUpdate)],
        );
        assert_eq!(done.update.status, DeviceStatus::UpToDate);
    }

    #[test]
    fn candidate_ids_are_stable_and_distinct() {
        let a = candidate_id(&DeviceId::from(r"PCI\X\1"), SourceId::WindowsUpdate, "k");
        assert_eq!(
            a,
            candidate_id(&DeviceId::from(r"pci\x\1"), SourceId::WindowsUpdate, "k")
        );
        assert_ne!(
            a,
            candidate_id(&DeviceId::from(r"PCI\X\1"), SourceId::DriverStore, "k")
        );
        assert_ne!(
            a,
            candidate_id(&DeviceId::from(r"PCI\X\1"), SourceId::WindowsUpdate, "j")
        );
    }
}
