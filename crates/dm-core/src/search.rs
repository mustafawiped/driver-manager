//! What a search covered, per source and per device, and why a device got no driver
//! (D22 coverage, D30 `NoDriverReason`, D37 "not checked yet"). ARCHITECTURE.md 9.2,
//! 10.6, 10.8 and 17.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::ids::{CandidateId, SourceId};

/// Why work stopped before it finished (D37).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum StopReason {
    /// The user cancelled the search.
    Cancelled,
    /// The source's time budget ran out (ARCHITECTURE.md 17).
    OutOfTime,
}

/// How far the search got for one device, over all sources planned for it. The device
/// list shows it next to the badge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum CheckState {
    /// No search has run since the scan.
    NotSearched,
    /// "Not checked yet": a search runs and has not reached this device, or every source
    /// planned for it stopped before reaching it (D37). Never reported as "no driver".
    NotCheckedYet,
    /// Left out of the search by rule: no driver needed (D17, 8.3), a software device, or
    /// a device that no enabled source covers (D31 policy, D37 skip list).
    LeftOut,
    /// At least one planned source did not finish for this device: it failed, ran out of
    /// budget, or left a capped Catalog list (D22). Answers are "search incomplete".
    Partial,
    /// Kept for the UI bindings; no longer produced, since the Microsoft Update Catalog is
    /// lenient (`from_coverage`).
    CatalogPending,
    /// Every planned source finished for this device with complete results.
    Complete,
}

impl CheckState {
    /// Combines the per-source coverage of one device. An empty list means no source was
    /// planned for it. The Microsoft Update Catalog is lenient: a Catalog that did not
    /// reach the device, failed or capped its list never holds the device back, so a
    /// device the other sources checked is complete ("up to date" when nothing newer was
    /// found).
    pub fn from_coverage(coverage: &[SourceCoverage]) -> Self {
        let catalog = |c: &SourceCoverage| c.source == SourceId::MicrosoftUpdateCatalog;
        if coverage.is_empty() {
            Self::LeftOut
        } else if coverage.iter().any(|c| !catalog(c))
            && coverage
                .iter()
                .all(|c| c.state == CoverageState::NotReached)
        {
            Self::NotCheckedYet
        } else if coverage
            .iter()
            .all(|c| c.state == CoverageState::Complete || catalog(c))
        {
            Self::Complete
        } else {
            Self::Partial
        }
    }
}

/// How far one source got for one device.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum CoverageState {
    /// Every query for the device answered in full.
    Complete,
    /// Answered, but not in full: a Catalog partition is still capped at 1000 rows, the
    /// details of some rows were not fetched in budget, or a page looked short during an
    /// incident (D22: treated as unknown, never as "no driver").
    Partial,
    /// The source failed for this device (network, format change, platform error).
    Failed,
    /// The source stopped (cancel or budget) before it reached this device.
    NotReached,
}

/// A rung of the Catalog query ladder (D22, D41).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum IdLevel {
    /// L1: the device's most specific hardware ID.
    MostSpecific,
    /// L2: the same ID without its `REV_` part.
    WithoutRevision,
    /// L3: PCI `VEN&DEV`, USB `VID&PID`, or `HDAUDIO\FUNC_01&VEN&DEV`.
    VendorDevice,
    /// A print queue's `USBPRINT\` or `WSDPRINT\` ID (D41). Used from Phase 5.
    PrintQueue,
}

/// One Catalog search request, or its answer from the parsed-result cache (D22).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct QueryRecord {
    pub level: IdLevel,
    /// The ID searched for: a hardware or compatible ID, never an instance ID or a name.
    pub id: String,
    /// The quoted OS label added to split a capped list, for example `"Windows 10"`
    /// (with its quotes). `None` for the plain query.
    pub partition: Option<String>,
    /// The total the page reported ("1 - 25 of 1000"); `None` when it showed none.
    pub reported_total: Option<u32>,
    /// Rows read from the answer.
    pub rows: u32,
    /// The answer reached the 1000-row cap, so rows are missing.
    pub capped: bool,
    /// Served from the parsed-result cache, not from the network.
    pub cached: bool,
    /// RFC 3339 UTC time the answer was fetched (for a cached answer: when it was cached).
    pub at: String,
}

/// What one source covered for one device (D22, D30 coverage record).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SourceCoverage {
    pub source: SourceId,
    pub state: CoverageState,
    /// Raw results for this device before screening: WUA driver entries, Catalog rows,
    /// Driver Store driver nodes.
    pub results: u32,
    /// Catalog queries made for this device; empty for other sources.
    pub queries: Vec<QueryRecord>,
    /// RFC 3339 UTC time the source finished with this device.
    pub checked_at: Option<String>,
    /// RFC 3339 UTC time of the oldest data used for this device (D39 "data as of").
    pub data_as_of: Option<String>,
    /// The Catalog has more than its 1000-result cap for this device even when narrowed by
    /// Windows version, so only the newest results were read (the Catalog lists the most
    /// recently updated first). The device counts as complete; the UI says why.
    #[serde(default)]
    pub too_many_results: bool,
}

/// Why the app offers no driver for a device (D30). Phase 3 sets R1, a provisional R3,
/// R9, R11 and R12 (`Unidentified`); Phase 4 sets R2 to R7 and `PackageDefective`; Phase 5
/// sets R10. The wording never says that only unofficial sites have a driver, and says
/// plainly that the app does not use unofficial download sites.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum NoDriverReason {
    /// R1: the driver that ships with Windows is the best one found.
    InboxIsBest,
    /// R2: no package has an x64 driver for this device (D26 P1, P3).
    NoX64Package,
    /// R3: every package found excludes this Windows version. In Phase 3 provisional: only
    /// never-offered OS labels were found (D22).
    OsExcluded,
    /// R4: the packages use a driver model Windows removed (D26 P5).
    DriverModelRemoved,
    /// R5: no package has a signature the app accepts (D8).
    SignatureNotAccepted,
    /// R6: the packages are known vulnerable drivers (D27).
    BlockedVulnerable,
    /// R7: the packages would not load with memory integrity on (D28).
    BlockedHvci,
    /// R8: the organization manages driver updates on this PC (D9).
    ManagedByPolicy,
    /// R9: the packages are probably made for another maker's computers. Rests on the
    /// Catalog's Company field, an [unverified] signal (V-40).
    OemTargetedOnly,
    /// R10: the vendor's archive for this device is gone (EOL knowledge file, D36).
    VendorArchiveGone,
    /// R11: no official source the app uses has a driver for this device.
    NoOfficialSource,
    /// R12: the only package is defective, for example a missing install section (D26 P1).
    PackageDefective,
    /// R12: the device cannot be identified: vendor ID 0000 or FFFF, or no hardware IDs.
    Unidentified,
}

/// The check that turned a candidate down, for the evidence trail (D30).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ScreenStep {
    /// The INF class is `Firmware`, `Extension` or `SoftwareComponent` (D16, 10.2 item 1).
    InfClass,
    /// A never-offered Catalog label: pre-Vista, excluded, or a Dynamic Update product (D22).
    OsLabel,
    /// The Catalog details gate, P0 (D22, D26).
    DetailsGate,
    /// Not built for x64.
    Architecture,
    /// Windows Update stopped offering it: possibly withdrawn (D34).
    PossiblyWithdrawn,
    /// Built for older Windows and an unflagged candidate passed (D23).
    OlderWindows,
    /// Windows would not select it over the installed driver (`Same`, `Older`, `LowerRank`).
    Rank,
    /// A package check after download: P1, P3, P5 (Phase 4).
    Package,
    /// The catalog signature or policy, 11.2 step 7 (Phase 4).
    Signature,
    /// A known vulnerable driver, P4 (Phase 4).
    Vulnerable,
    /// Memory integrity, P6 (Phase 4).
    MemoryIntegrity,
}

/// One candidate the app found and turned down.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Rejection {
    pub source: SourceId,
    /// Set when the candidate is listed in the device's all-candidates view.
    pub candidate: Option<CandidateId>,
    pub title: String,
    pub step: ScreenStep,
    /// One plain sentence.
    pub detail: String,
}

/// The answer for a device that has no offered candidate after a search (D30).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct NoDriverExplanation {
    pub reason: NoDriverReason,
    /// Rests on source metadata only; a package check could still change it. Every Phase 3
    /// answer except R1 is provisional.
    pub provisional: bool,
    /// A source did not finish for this device (`CheckState::Partial` or `NotCheckedYet`):
    /// the UI says "search incomplete" instead of giving a final answer.
    pub incomplete: bool,
    /// Every candidate found and the step that turned it down, most important first.
    pub evidence: Vec<Rejection>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn coverage(state: CoverageState) -> SourceCoverage {
        SourceCoverage {
            too_many_results: false,
            source: SourceId::WindowsUpdate,
            state,
            results: 0,
            queries: vec![],
            checked_at: None,
            data_as_of: None,
        }
    }

    #[test]
    fn check_state_combines_sources() {
        use CoverageState::*;
        let state = |list: &[CoverageState]| {
            CheckState::from_coverage(&list.iter().map(|s| coverage(*s)).collect::<Vec<_>>())
        };
        assert_eq!(state(&[]), CheckState::LeftOut);
        assert_eq!(state(&[NotReached, NotReached]), CheckState::NotCheckedYet);
        assert_eq!(state(&[Complete, Complete]), CheckState::Complete);
        assert_eq!(state(&[Complete, NotReached]), CheckState::Partial);
        assert_eq!(state(&[Complete, Partial]), CheckState::Partial);
        assert_eq!(state(&[Failed]), CheckState::Partial);
        let catalog = |state| SourceCoverage {
            source: SourceId::MicrosoftUpdateCatalog,
            ..coverage(state)
        };
        // The Catalog never holds a device back once the other sources checked it.
        for c in [NotReached, Failed, Partial] {
            assert_eq!(
                CheckState::from_coverage(&[coverage(Complete), catalog(c)]),
                CheckState::Complete
            );
        }
        assert_eq!(
            CheckState::from_coverage(&[coverage(Failed), catalog(NotReached)]),
            CheckState::Partial
        );
        assert_eq!(
            CheckState::from_coverage(&[coverage(NotReached), catalog(NotReached)]),
            CheckState::NotCheckedYet
        );
    }
}
