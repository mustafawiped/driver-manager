use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{
    candidate::InstallMethod,
    ids::{CandidateId, DeviceId, HistoryId, PlanId},
    signature::SignatureKind,
    version::{DriverDate, DriverVersion},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum RiskFlag {
    /// Storage controller or system device: a bad driver can stop Windows from booting.
    BootCritical,
    /// The screen goes black or flickers while a display driver installs.
    DisplayFlicker,
    /// Network drops while a network driver installs.
    NetworkDrop,
    /// The item also changes devices the user did not select: the package installs on them
    /// too, or a rollback removes the package they use.
    AffectsOtherDevices,
    RebootLikely,
    /// Metadata came from an undocumented endpoint (a `TrustTier::FragileScrape` source).
    FragileSource,
    /// Vendor code will run: an extract-only step (`ExtractedInf`) or a vendor installer.
    RunsVendorCode,
    AttestationSigned,
    /// Found only in the Microsoft Update Catalog: Windows Update does not offer it to this PC.
    /// Catalog packages can be meant for other manufacturers' systems.
    NotOfferedByWindowsUpdate,
    /// A chip vendor's generic driver would replace the driver the PC maker provides.
    ReplacesOemDriver,
    /// Made for Windows 7, 8 or 8.1 (D23): a legacy Catalog label class, a Win7 or Win8 OEM
    /// catalog key, or an INF without an `NTamd64.10.0` section whose catalog has no
    /// `2:10.0` OSAttr. A label, not an applicability gate. Never best, never preselected,
    /// never in a batch; shown after a per-device opt-in, with "Made for Windows 7/8.1,
    /// signed by Microsoft. Windows Update does not offer it for this Windows version."
    BuiltForOlderWindows,
    /// Windows Update offered this driver before and no longer does: Microsoft may have
    /// withdrawn it (D34). Its Catalog copy is listed only in the all-candidates view.
    PossiblyWithdrawn,
    /// The Catalog's Company for the package is neither this PC's maker nor the device's
    /// chip vendor, so it is probably made for another maker's computers (D22, R9). The
    /// signal is [unverified] (V-40): Company can also be a board partner.
    MadeForOtherMaker,
    /// Removing the driver leaves a device without one: Windows has no other match for it.
    NoOtherDriver,
    /// Removing the driver may stop a keyboard, mouse or touchpad, or the USB or Bluetooth
    /// controller one is connected through.
    MayLoseInput,
    /// Removing the driver may leave the PC without the network it needs to get one again.
    MayLoseNetwork,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum PlanItemKind {
    Install,
    Rollback,
    /// Delete the exported backup of the history entry in `history_id`. No driver changes:
    /// `to` shows the backed-up driver, and `install_method` is `InfPackage`.
    DeleteBackup,
    /// Remove the driver package the device uses. `to` is the driver Windows is expected to
    /// choose next; all its fields are empty when there is none.
    Remove,
    /// Install the driver the device already uses once more: `to` equals `from`.
    Reinstall,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DriverSnapshot {
    pub inf_name: Option<String>,
    pub provider: Option<String>,
    #[ts(type = "string | null")]
    pub version: Option<DriverVersion>,
    #[ts(type = "string | null")]
    pub date: Option<DriverDate>,
    pub signature: SignatureKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PlanItem {
    pub kind: PlanItemKind,
    /// Set for `Install`.
    pub candidate_id: Option<CandidateId>,
    /// Set for `Rollback` and `DeleteBackup`.
    pub history_id: Option<HistoryId>,
    pub title: String,
    /// Devices the user selected.
    pub devices: Vec<DeviceId>,
    /// Other present devices the item also changes: the package would install on them too,
    /// or (rollback method 3, `Remove`) they use the package it removes. Shown in the
    /// confirmation dialog.
    pub also_affected: Vec<DeviceId>,
    pub from: Option<DriverSnapshot>,
    pub to: DriverSnapshot,
    /// Never `WindowsUpdateOnly`: no plan takes such a candidate (`PlanRequest`).
    pub install_method: InstallMethod,
    pub risks: Vec<RiskFlag>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "state", rename_all = "camelCase")]
#[ts(export)]
pub enum RestorePointPlan {
    WillCreate,
    /// System Protection is off on the system drive (the Windows 11 default).
    Disabled,
    /// Windows silently reuses a point created in the last 24 hours (ARCHITECTURE.md, section 12).
    MayBeSkipped {
        since: String,
    },
    /// The unprivileged app cannot tell; the helper finds out when it tries.
    Unknown,
    /// Dry run, or a plan that only deletes backups: no driver changes.
    NotNeeded,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct InstallPlan {
    pub id: PlanId,
    pub created_at: String,
    pub dry_run: bool,
    pub items: Vec<PlanItem>,
    pub restore_point: RestorePointPlan,
    pub needs_elevation: bool,
    /// SHA-256 over the canonical plan JSON. The UI echoes it in `Confirmation`;
    /// the backend refuses to run a plan whose state changed since it was shown.
    pub fingerprint: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Confirmation {
    pub plan_id: PlanId,
    pub fingerprint: String,
    /// Must contain every risk flag present in the plan.
    pub acknowledged_risks: Vec<RiskFlag>,
    /// The user accepts continuing when Windows cannot create a new restore point.
    /// Required to run a plan whose restore point is `Disabled` or `MayBeSkipped`. With
    /// `Unknown` and `false`, the helper stops before any change if no point can be made.
    /// This is the only restore-point consent; the helper's own dialog shows it (D21).
    pub proceed_without_restore_point: bool,
}
