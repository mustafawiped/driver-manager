//! Install, rollback and backup-deletion plans (ARCHITECTURE.md 7.3, 7.4, 12.2, 12.4;
//! CONTRACTS.md `InstallPlan`, `PlanRequest`, `Confirmation`).
//!
//! A plan is built from what the app already knows, before anything downloads, so the
//! user confirms before large downloads start. Its fingerprint is the SHA-256 of the
//! plan's content (everything but its ID, creation time and the fingerprint itself) as
//! canonical JSON; `execute_plan` builds the plan again from the same request and refuses
//! with `PlanChanged` when the fingerprint differs (7.3).

use dm_core::{t, ts};
use std::collections::HashMap;

use dm_core::{
    candidate::InstallMethod,
    device::{Device, DeviceCategory, InstalledDriver, is_third_party_inf},
    error::{AppError, ErrorCode},
    helper_proto::{ReinstallOrder, RemoveOrder},
    history::{HistoryAction, HistoryEntry, RollbackAvailability},
    ids::{CandidateId, DeviceId, HistoryId, PlanId},
    ipc::{DeviceView, InventorySnapshot, RestoreStatus},
    job::ItemOutcome,
    plan::{
        Confirmation, DriverSnapshot, InstallPlan, PlanItem, PlanItemKind, RestorePointPlan,
        RiskFlag,
    },
    platform::StoreDriver,
    signature::SignatureKind,
    source::TrustTier,
};
use sha2::{Digest, Sha256};
use time::{Duration, OffsetDateTime, format_description::well_known::Rfc3339};

use crate::{history, matching::CandidateRecord, search::SearchState};

/// Windows reuses a restore point created within this window (12.2).
pub const RESTORE_POINT_REUSE: Duration = Duration::hours(24);

/// Every risk flag, in the order plans list them.
const RISK_ORDER: [RiskFlag; 16] = [
    RiskFlag::BootCritical,
    RiskFlag::NoOtherDriver,
    RiskFlag::MayLoseInput,
    RiskFlag::MayLoseNetwork,
    RiskFlag::RebootLikely,
    RiskFlag::AffectsOtherDevices,
    RiskFlag::DisplayFlicker,
    RiskFlag::NetworkDrop,
    RiskFlag::RunsVendorCode,
    RiskFlag::AttestationSigned,
    RiskFlag::FragileSource,
    RiskFlag::NotOfferedByWindowsUpdate,
    RiskFlag::MadeForOtherMaker,
    RiskFlag::ReplacesOemDriver,
    RiskFlag::BuiltForOlderWindows,
    RiskFlag::PossiblyWithdrawn,
];

/// What the plan needs from the backend state. `snapshot` is the stored inventory with
/// its scan generation; `None` before the first scan.
#[derive(Clone, Copy)]
pub struct PlanWorld<'a> {
    pub snapshot: Option<(u64, &'a InventorySnapshot)>,
    pub search: &'a SearchState,
}

/// The request a plan came from, kept so `execute_plan` can build it again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum PlanSpec {
    Install {
        candidates: Vec<CandidateId>,
        dry_run: bool,
    },
    Rollback {
        history_id: HistoryId,
        dry_run: bool,
    },
    DeleteBackup {
        history_id: HistoryId,
    },
    Remove {
        device: DeviceId,
        dry_run: bool,
    },
    Reinstall {
        device: DeviceId,
        dry_run: bool,
    },
}

impl PlanSpec {
    pub(crate) fn dry_run(&self) -> bool {
        match self {
            Self::Install { dry_run, .. }
            | Self::Rollback { dry_run, .. }
            | Self::Remove { dry_run, .. }
            | Self::Reinstall { dry_run, .. } => *dry_run,
            Self::DeleteBackup { .. } => false,
        }
    }
}

/// What a job does for one plan item, beyond what `PlanItem` shows.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Work {
    Install {
        record: Box<CandidateRecord>,
        view: Box<DeviceView>,
    },
    Rollback {
        entry: HistoryEntry,
    },
    DeleteBackup {
        entry: HistoryEntry,
    },
    /// The order without the risks the user acknowledged; the job adds those.
    Remove(RemoveOrder),
    Reinstall(ReinstallOrder),
}

/// A plan's items before the restore-point state and the fingerprint are added.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Draft {
    pub items: Vec<PlanItem>,
    pub work: Vec<Work>,
}

fn invalid(message: &str) -> AppError {
    AppError::new(ErrorCode::InvalidInput, message)
}

fn not_found(message: &str) -> AppError {
    AppError::new(ErrorCode::NotFound, message)
}

pub(crate) fn same_device(a: &DeviceId, b: &DeviceId) -> bool {
    a.0.eq_ignore_ascii_case(&b.0)
}

/// The installed driver as a plan shows it.
pub fn driver_snapshot(driver: Option<&InstalledDriver>) -> Option<DriverSnapshot> {
    driver.map(|d| DriverSnapshot {
        inf_name: Some(d.inf_name.clone()),
        provider: d.provider.clone(),
        version: d.version,
        date: d.date,
        signature: d
            .signature
            .as_ref()
            .map_or(SignatureKind::Unknown, |s| s.kind),
    })
}

/// "No driver": what a rollback returns to when the device had none before.
fn no_driver() -> DriverSnapshot {
    DriverSnapshot {
        inf_name: None,
        provider: None,
        version: None,
        date: None,
        signature: SignatureKind::Unknown,
    }
}

/// Sorted by [`RISK_ORDER`], without duplicates.
pub(crate) fn ordered(risks: impl IntoIterator<Item = RiskFlag>) -> Vec<RiskFlag> {
    let mut have: Vec<RiskFlag> = risks.into_iter().collect();
    have.dedup();
    RISK_ORDER
        .iter()
        .copied()
        .filter(|r| have.contains(r))
        .collect()
}

/// The risks that come from the devices an item changes (12.4, CONTRACTS.md `RiskFlag`).
pub(crate) fn device_risks(target: &Device, others: &[&Device]) -> Vec<RiskFlag> {
    let mut risks = Vec::new();
    if std::iter::once(target)
        .chain(others.iter().copied())
        .any(|d| d.category.is_boot_critical())
    {
        risks.extend([RiskFlag::BootCritical, RiskFlag::RebootLikely]);
    }
    if !others.is_empty() {
        risks.push(RiskFlag::AffectsOtherDevices);
    }
    for d in std::iter::once(target).chain(others.iter().copied()) {
        match d.category {
            DeviceCategory::Display => risks.push(RiskFlag::DisplayFlicker),
            DeviceCategory::Network => risks.push(RiskFlag::NetworkDrop),
            _ => {}
        }
    }
    risks
}

/// The risks of removing the driver of `target` and `others` (12.7). A removal has no short
/// network drop: the network may stay away, so it gets its own flag.
fn removal_risks(target: &Device, others: &[&Device], no_other_driver: bool) -> Vec<RiskFlag> {
    let mut risks = device_risks(target, others);
    risks.retain(|r| *r != RiskFlag::NetworkDrop);
    let any = |f: fn(DeviceCategory) -> bool| {
        std::iter::once(target)
            .chain(others.iter().copied())
            .any(|d| f(d.category))
    };
    if no_other_driver {
        risks.push(RiskFlag::NoOtherDriver);
    }
    if any(DeviceCategory::carries_input) {
        risks.push(RiskFlag::MayLoseInput);
    }
    if any(|c| c == DeviceCategory::Network) {
        risks.push(RiskFlag::MayLoseNetwork);
    }
    risks
}

fn present<'a>(snapshot: &'a InventorySnapshot, id: &DeviceId) -> Option<&'a DeviceView> {
    snapshot
        .devices
        .iter()
        .find(|v| same_device(&v.device.id, id) && v.device.state.present)
}

fn has_id(device: &Device, id: &str) -> bool {
    device
        .hardware_ids
        .iter()
        .chain(&device.compatible_ids)
        .any(|x| x.eq_ignore_ascii_case(id))
}

/// Install items for `candidates` (7.3). An install plan takes only candidates that
/// `is_installable`; a dry run also takes those that `is_checkable`. `ExtractedInf` and
/// `VendorInstaller` candidates are not supported by this build. `learned` holds the exact
/// also-affected sets earlier jobs found with the oracle, so a re-plan after `PlanChanged`
/// shows them.
pub(crate) fn install_draft(
    world: PlanWorld<'_>,
    candidates: &[CandidateId],
    dry_run: bool,
    learned: &HashMap<CandidateId, Vec<DeviceId>>,
) -> Result<Draft, AppError> {
    let Some((generation, snapshot)) = world.snapshot else {
        return Err(not_found(
            ts!(tr: "Önce cihazları tarayın.", en: "Scan the devices first."),
        ));
    };
    if candidates.is_empty() {
        return Err(invalid(
            ts!(tr: "En az bir sürücü seçin.", en: "Choose at least one driver."),
        ));
    }
    let mut draft = Draft {
        items: Vec::new(),
        work: Vec::new(),
    };
    for id in candidates {
        let record = world
            .search
            .candidate(generation, id)
            .ok_or_else(|| not_found(ts!(tr: "Bu sürücü artık arama sonuçlarında yok. Yeniden arayın.", en: "This driver is no longer in the search results. Search again.")))?;
        let c = &record.candidate;
        let accepted = c.is_installable() || (dry_run && c.is_checkable());
        if !accepted {
            return Err(invalid(if dry_run {
                ts!(tr: "Bu sürücü denetlenemez.", en: "This driver cannot be checked.")
            } else {
                ts!(tr: "Bu sürücü buradan kurulamaz.", en: "This driver cannot be installed from here.")
            })
            .with_detail(format!("candidate {id}: verdict {:?}", c.verdict)));
        }
        match c.install_method {
            InstallMethod::InfPackage | InstallMethod::LocalPackage => {}
            InstallMethod::ExtractedInf | InstallMethod::VendorInstaller => {
                return Err(AppError::new(
                    ErrorCode::NotSupported,
                    ts!(tr: "Bu sürüm, üreticinin kurulum programıyla gelen sürücüleri kuramaz.", en: "This version cannot install drivers that come with the vendor's installer."),
                )
                .with_detail(format!("install method {:?}", c.install_method)));
            }
            InstallMethod::WindowsUpdateOnly => {
                return Err(invalid(
                    ts!(tr: "Bu sürücüyü yalnızca Windows Update kurabilir.", en: "Only Windows Update can install this driver."),
                ));
            }
        }
        let view = present(snapshot, &c.device_id)
            .ok_or_else(|| not_found(ts!(tr: "Cihaz artık bağlı değil. Yeniden tarayın.", en: "The device is no longer connected. Scan again.")))?;
        if draft
            .items
            .iter()
            .any(|i| i.devices.iter().any(|d| same_device(d, &c.device_id)))
        {
            return Err(invalid(
                ts!(tr: "Her cihaz için tek bir sürücü seçin.", en: "Choose one driver per device."),
            ));
        }
        let device = &view.device;
        let matched = c.matched.as_ref().map(|m| m.id.as_str());
        let learned = learned.get(id).map(Vec::as_slice).unwrap_or_default();
        let others: Vec<&Device> = snapshot
            .devices
            .iter()
            .map(|v| &v.device)
            .filter(|d| d.state.present && !same_device(&d.id, &device.id))
            .filter(|d| {
                matched.is_some_and(|m| has_id(d, m))
                    || learned.iter().any(|l| same_device(l, &d.id))
            })
            .collect();
        let mut risks = c.risks.clone();
        risks.extend(device_risks(device, &others));
        if c.signature == SignatureKind::Attestation {
            risks.push(RiskFlag::AttestationSigned);
        }
        if c.trust == TrustTier::FragileScrape {
            risks.push(RiskFlag::FragileSource);
        }
        draft.items.push(PlanItem {
            kind: PlanItemKind::Install,
            candidate_id: Some(c.id.clone()),
            history_id: None,
            title: {
                let (device, driver) = (&device.name, &c.title);
                t!(tr: "{device} için {driver}", en: "{driver} for {device}")
            },
            devices: vec![device.id.clone()],
            also_affected: others.iter().map(|d| d.id.clone()).collect(),
            from: driver_snapshot(device.driver.as_ref()),
            to: DriverSnapshot {
                inf_name: None,
                provider: c.provider.clone(),
                version: c.version,
                date: c.date,
                signature: c.signature,
            },
            install_method: c.install_method,
            risks: ordered(risks),
        });
        draft.work.push(Work::Install {
            record: Box::new(record.clone()),
            view: Box::new(view.clone()),
        });
    }
    Ok(draft)
}

fn entry_by_id<'a>(
    entries: &'a [HistoryEntry],
    id: &HistoryId,
) -> Result<&'a HistoryEntry, AppError> {
    entries.iter().find(|e| &e.id == id).ok_or_else(|| {
        not_found(ts!(tr: "Bu geçmiş kaydı yok.", en: "This history entry does not exist."))
    })
}

/// The driver a `Remove` or `Reinstall` acts on: the one a present device uses now.
pub(crate) struct DriverTarget<'a> {
    pub device: &'a Device,
    pub driver: &'a InstalledDriver,
    /// Every other present device on the same INF.
    pub others: Vec<&'a Device>,
}

/// Checks what both operations need (12.7): a scan, a PC this app may change (D9, D15), a
/// present device with a driver, and no firmware, which this app never changes.
pub(crate) fn driver_target<'a>(
    snapshot: Option<&'a InventorySnapshot>,
    id: &DeviceId,
) -> Result<DriverTarget<'a>, AppError> {
    let snapshot = snapshot.ok_or_else(|| {
        not_found(ts!(tr: "Önce cihazları tarayın.", en: "Scan the devices first."))
    })?;
    if snapshot.system.managed {
        return Err(AppError::new(
            ErrorCode::ManagedByPolicy,
            ts!(tr: "Bu bilgisayardaki sürücü güncellemelerini kuruluşunuz yönetiyor.", en: "Your organization manages driver updates on this PC."),
        ));
    }
    if snapshot.system.read_only {
        return Err(AppError::new(
            ErrorCode::NotSupported,
            ts!(tr: "Uygulama bu bilgisayarda sürücü değiştiremez.", en: "The app cannot change drivers on this PC."),
        ));
    }
    let device = &present(snapshot, id)
        .ok_or_else(|| not_found(ts!(tr: "Cihaz artık bağlı değil. Yeniden tarayın.", en: "The device is no longer connected. Scan again.")))?
        .device;
    let driver = device.driver.as_ref().ok_or_else(|| {
        invalid(ts!(tr: "Bu cihazın kurulu bir sürücüsü yok.", en: "This device has no installed driver."))
    })?;
    if device.category == DeviceCategory::Firmware {
        return Err(AppError::new(
            ErrorCode::NotSupported,
            ts!(tr: "Uygulama donanım yazılımını değiştirmez.", en: "The app does not change firmware."),
        ));
    }
    let others = snapshot
        .devices
        .iter()
        .map(|v| &v.device)
        .filter(|d| d.state.present && !same_device(&d.id, &device.id))
        .filter(|d| {
            d.driver
                .as_ref()
                .is_some_and(|x| x.inf_name.eq_ignore_ascii_case(&driver.inf_name))
        })
        .collect();
    Ok(DriverTarget {
        device,
        driver,
        others,
    })
}

/// A driver that ships with Windows cannot be removed (12.7).
pub(crate) fn check_removable(target: &DriverTarget<'_>) -> Result<(), AppError> {
    if is_third_party_inf(&target.driver.inf_name) {
        return Ok(());
    }
    Err(AppError::new(
        ErrorCode::NotSupported,
        ts!(tr: "Bu sürücü Windows'un bir parçası ve kaldırılamaz.", en: "This driver is part of Windows and cannot be removed."),
    ))
}

/// A removal item (12.7). `next` holds what Windows would choose without the package, for
/// the device and then for each of `target.others`. A device without another driver is a
/// risk the user must acknowledge; for a device Windows needs to start it is refused.
pub(crate) fn remove_draft(
    target: &DriverTarget<'_>,
    next: &[Option<StoreDriver>],
) -> Result<Draft, AppError> {
    check_removable(target)?;
    let DriverTarget {
        device,
        driver,
        others,
    } = target;
    let without: Vec<&Device> = std::iter::once(*device)
        .chain(others.iter().copied())
        .enumerate()
        .filter(|(i, _)| next.get(*i).is_none_or(Option::is_none))
        .map(|(_, d)| d)
        .collect();
    if without.iter().any(|d| d.category.is_boot_critical()) {
        return Err(AppError::new(
            ErrorCode::NotSupported,
            ts!(tr: "Windows'un başlaması için gereken bir cihazın başka sürücüsü yok, bu yüzden bu sürücü kaldırılamaz.", en: "A device Windows needs to start has no other driver, so this driver cannot be removed."),
        ));
    }
    let to = next
        .first()
        .and_then(Option::as_ref)
        .map_or_else(no_driver, |d| DriverSnapshot {
            inf_name: d
                .inf_path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned()),
            provider: d.provider.clone(),
            version: d.version,
            date: d.date,
            signature: d
                .signature
                .as_ref()
                .map_or(SignatureKind::Unknown, |s| s.kind),
        });
    let also_affected: Vec<DeviceId> = others.iter().map(|d| d.id.clone()).collect();
    let item = PlanItem {
        kind: PlanItemKind::Remove,
        candidate_id: None,
        history_id: None,
        title: {
            let device = &device.name;
            t!(tr: "Sürücüyü kaldır: {device}", en: "Remove the driver: {device}")
        },
        devices: vec![device.id.clone()],
        also_affected: also_affected.clone(),
        from: driver_snapshot(Some(driver)),
        to,
        install_method: InstallMethod::InfPackage,
        risks: ordered(removal_risks(device, others, !without.is_empty())),
    };
    Ok(Draft {
        items: vec![item],
        work: vec![Work::Remove(RemoveOrder {
            device: device.id.clone(),
            inf_name: driver.inf_name.clone(),
            also_affected,
            acknowledged_risks: Vec::new(),
        })],
    })
}

/// A reinstall item (12.7): the device's own driver again, on this device alone. Windows
/// finds the driver by its version and date, so both must be known.
pub(crate) fn reinstall_draft(target: &DriverTarget<'_>) -> Result<Draft, AppError> {
    let DriverTarget { device, driver, .. } = target;
    let from = driver_snapshot(Some(driver));
    let Some(to) = from
        .clone()
        .filter(|d| d.version.is_some() && d.date.is_some())
    else {
        return Err(AppError::new(
            ErrorCode::NotSupported,
            ts!(tr: "Windows bu sürücünün sürümünü ve tarihini bildirmiyor, bu yüzden yeniden yüklenemez.", en: "Windows does not report this driver's version and date, so it cannot be reinstalled."),
        ));
    };
    let item = PlanItem {
        kind: PlanItemKind::Reinstall,
        candidate_id: None,
        history_id: None,
        title: {
            let device = &device.name;
            t!(tr: "Sürücüyü yeniden yükle: {device}", en: "Reinstall the driver: {device}")
        },
        devices: vec![device.id.clone()],
        also_affected: Vec::new(),
        from,
        to,
        install_method: InstallMethod::InfPackage,
        risks: ordered(device_risks(device, &[])),
    };
    Ok(Draft {
        items: vec![item],
        work: vec![Work::Reinstall(ReinstallOrder {
            device: device.id.clone(),
            inf_name: driver.inf_name.clone(),
            acknowledged_risks: Vec::new(),
        })],
    })
}

/// A rollback item (7.4, 12.4). Only an `Install`, `VendorInstall` or `Remove` entry that is
/// still available can be rolled back, on a device that is present. Its outcome is
/// `Installed`, or `Failed` when the helper recorded a change it could not finish or confirm
/// (a failed health check, or an install whose checks failed afterwards): the helper writes
/// history only when something changed, and keeps the backup for exactly this.
/// When the helper may have to use method 3 (the package was added by the job and no
/// backup exists, so the earlier driver was in-box), every other present device on the
/// package is listed as also affected.
pub(crate) fn rollback_draft(
    snapshot: Option<&InventorySnapshot>,
    entries: &[HistoryEntry],
    id: &HistoryId,
) -> Result<Draft, AppError> {
    let snapshot = snapshot.ok_or_else(|| {
        not_found(ts!(tr: "Önce cihazları tarayın.", en: "Scan the devices first."))
    })?;
    let entry = entry_by_id(entries, id)?;
    if !matches!(
        entry.action,
        HistoryAction::Install | HistoryAction::VendorInstall | HistoryAction::Remove
    ) || !matches!(
        entry.outcome,
        ItemOutcome::Installed(_) | ItemOutcome::Failed(_)
    ) {
        return Err(invalid(
            ts!(tr: "Yalnızca bir kurulum ya da kaldırma geri alınabilir.", en: "Only an install or a removal can be rolled back."),
        ));
    }
    if let RollbackAvailability::Unavailable { reason } = &entry.rollback {
        return Err(invalid(
            ts!(tr: "Bu değişiklik geri alınamaz.", en: "This change cannot be rolled back."),
        )
        .with_detail(reason.clone()));
    }
    let view = present(snapshot, &entry.device_id)
        .ok_or_else(|| not_found(ts!(tr: "Cihaz artık bağlı değil. Yeniden tarayın.", en: "The device is no longer connected. Scan again.")))?;
    let device = &view.device;
    let method_3 =
        entry.package_added_by_job && entry.backup_dir.is_none() && entry.published_inf.is_some();
    let others: Vec<&Device> = match (&entry.published_inf, method_3) {
        (Some(inf), true) => snapshot
            .devices
            .iter()
            .map(|v| &v.device)
            .filter(|d| d.state.present && !same_device(&d.id, &device.id))
            .filter(|d| {
                d.driver
                    .as_ref()
                    .is_some_and(|x| x.inf_name.eq_ignore_ascii_case(inf))
            })
            .collect(),
        _ => Vec::new(),
    };
    let item = PlanItem {
        kind: PlanItemKind::Rollback,
        candidate_id: None,
        history_id: Some(entry.id.clone()),
        title: {
            let device = &device.name;
            t!(tr: "Sürücüyü geri al: {device}", en: "Roll back the driver: {device}")
        },
        devices: vec![device.id.clone()],
        also_affected: others.iter().map(|d| d.id.clone()).collect(),
        from: driver_snapshot(device.driver.as_ref()),
        to: entry.from.clone().unwrap_or_else(no_driver),
        install_method: InstallMethod::InfPackage,
        risks: ordered(device_risks(device, &others)),
    };
    Ok(Draft {
        items: vec![item],
        work: vec![Work::Rollback {
            entry: entry.clone(),
        }],
    })
}

/// A backup-deletion item (12.4): the entry must have a backup that was not deleted yet.
/// The device does not need to be present. No driver changes.
pub(crate) fn delete_backup_draft(
    entries: &[HistoryEntry],
    id: &HistoryId,
) -> Result<Draft, AppError> {
    let entry = entry_by_id(entries, id)?;
    if entry.backup_dir.is_none() {
        return Err(invalid(
            ts!(tr: "Bu değişikliğin silinecek bir yedeği yok.", en: "This change has no backup to delete."),
        ));
    }
    if history::backup_deleted(entries, id) {
        return Err(invalid(
            ts!(tr: "Bu yedek zaten silindi.", en: "This backup was already deleted."),
        ));
    }
    let item = PlanItem {
        kind: PlanItemKind::DeleteBackup,
        candidate_id: None,
        history_id: Some(entry.id.clone()),
        title: {
            let device = &entry.device_name;
            t!(
                tr: "Önceki sürücünün yedeğini sil: {device}",
                en: "Delete the previous driver's backup: {device}",
            )
        },
        devices: vec![entry.device_id.clone()],
        also_affected: Vec::new(),
        from: None,
        to: entry.from.clone().unwrap_or_else(no_driver),
        install_method: InstallMethod::InfPackage,
        risks: Vec::new(),
    };
    Ok(Draft {
        items: vec![item],
        work: vec![Work::DeleteBackup {
            entry: entry.clone(),
        }],
    })
}

/// 12.2: the restore-point state the confirmation shows. `status` is `None` when it could
/// not be read.
pub fn restore_point_plan(
    dry_run: bool,
    only_deletes: bool,
    status: Option<&RestoreStatus>,
    now: OffsetDateTime,
) -> RestorePointPlan {
    if dry_run || only_deletes {
        return RestorePointPlan::NotNeeded;
    }
    let Some(status) = status else {
        return RestorePointPlan::Unknown;
    };
    if status.enabled == Some(false) {
        return RestorePointPlan::Disabled;
    }
    if let Some(last) = &status.last_created
        && let Ok(at) = OffsetDateTime::parse(last, &Rfc3339)
        && now - at < RESTORE_POINT_REUSE
        && at <= now + Duration::minutes(5)
    {
        return RestorePointPlan::MayBeSkipped {
            since: last.clone(),
        };
    }
    match status.enabled {
        Some(true) => RestorePointPlan::WillCreate,
        _ => RestorePointPlan::Unknown,
    }
}

/// SHA-256 over the plan's canonical JSON without its ID, creation time and fingerprint.
pub fn fingerprint(plan: &InstallPlan) -> String {
    let content = InstallPlan {
        id: PlanId(String::new()),
        created_at: String::new(),
        fingerprint: String::new(),
        ..plan.clone()
    };
    // serde_json writes struct fields in declaration order and no maps, so this is canonical.
    let json = serde_json::to_vec(&content).unwrap_or_default();
    hex::encode(Sha256::digest(&json))
}

/// The finished plan: a new ID, now, the restore-point state and the fingerprint.
pub(crate) fn finish(
    items: Vec<PlanItem>,
    dry_run: bool,
    restore: RestorePointPlan,
) -> InstallPlan {
    let mut plan = InstallPlan {
        id: PlanId(uuid::Uuid::new_v4().to_string()),
        created_at: crate::now_rfc3339(),
        dry_run,
        items,
        restore_point: restore,
        needs_elevation: !dry_run,
        fingerprint: String::new(),
    };
    plan.fingerprint = fingerprint(&plan);
    plan
}

/// The checks of 7.3 on a confirmation of `plan`: the same plan and fingerprint, every
/// risk acknowledged (a dry run changes nothing, so it needs none), and consent to go on
/// without a new restore point when Windows may not create one.
pub fn check_confirmation(plan: &InstallPlan, c: &Confirmation) -> Result<(), AppError> {
    if c.plan_id != plan.id {
        return Err(not_found(
            ts!(tr: "Bu plan artık yok. Yeniden plan oluşturun.", en: "This plan no longer exists. Create the plan again."),
        ));
    }
    if c.fingerprint != plan.fingerprint {
        return Err(AppError::new(
            ErrorCode::PlanChanged,
            ts!(tr: "Plan gösterildikten sonra değişti. Planı yeniden inceleyin.", en: "The plan changed after it was shown. Review the plan again."),
        ));
    }
    if plan.dry_run {
        return Ok(());
    }
    let missing: Vec<RiskFlag> = ordered(plan.items.iter().flat_map(|i| i.risks.iter().copied()))
        .into_iter()
        .filter(|r| !c.acknowledged_risks.contains(r))
        .collect();
    if !missing.is_empty() {
        return Err(invalid(ts!(tr: "Önce planda gösterilen her riski onaylayın.", en: "First acknowledge every risk the plan shows."))
            .with_detail(format!("not acknowledged: {missing:?}")));
    }
    let needs_consent = matches!(
        plan.restore_point,
        RestorePointPlan::Disabled | RestorePointPlan::MayBeSkipped { .. }
    );
    if needs_consent && !c.proceed_without_restore_point {
        return Err(invalid(
            ts!(tr: "Windows yeni bir geri yükleme noktası oluşturmayabilir. Önce geri yükleme noktası olmadan devam etmeyi kabul edin.", en: "Windows may not create a new restore point. First agree to continue without a restore point."),
        ));
    }
    Ok(())
}

/// Whether the plan's items are all backup deletions.
pub(crate) fn only_deletes(items: &[PlanItem]) -> bool {
    !items.is_empty() && items.iter().all(|i| i.kind == PlanItemKind::DeleteBackup)
}

#[cfg(test)]
mod tests {
    use dm_core::{device::DeviceCategory, history::HistoryAction};
    use time::macros::datetime;

    use super::*;
    use crate::{
        history::tests::{entry, reverting},
        matching::tests::{draft, nic, nic_on_realtek},
        testkit::{self, FakeSource},
    };
    use dm_core::ids::SourceId;

    fn status(enabled: Option<bool>, last: Option<&str>) -> RestoreStatus {
        RestoreStatus {
            enabled,
            last_created: last.map(str::to_owned),
        }
    }

    #[test]
    fn restore_point_states_follow_12_2() {
        let now = datetime!(2026-12-15 12:00 UTC);
        let on = status(Some(true), Some("2026-12-01T00:00:00Z"));
        assert_eq!(
            restore_point_plan(true, false, Some(&on), now),
            RestorePointPlan::NotNeeded
        );
        assert_eq!(
            restore_point_plan(false, true, Some(&on), now),
            RestorePointPlan::NotNeeded
        );
        assert_eq!(
            restore_point_plan(false, false, Some(&on), now),
            RestorePointPlan::WillCreate
        );
        assert_eq!(
            restore_point_plan(false, false, Some(&status(Some(false), None)), now),
            RestorePointPlan::Disabled
        );
        let recent = status(None, Some("2026-12-15T02:00:00Z"));
        assert_eq!(
            restore_point_plan(false, false, Some(&recent), now),
            RestorePointPlan::MayBeSkipped {
                since: "2026-12-15T02:00:00Z".into()
            }
        );
        assert_eq!(
            restore_point_plan(false, false, Some(&status(None, None)), now),
            RestorePointPlan::Unknown
        );
        assert_eq!(
            restore_point_plan(false, false, None, now),
            RestorePointPlan::Unknown
        );
        let garbled = status(Some(true), Some("yesterday"));
        assert_eq!(
            restore_point_plan(false, false, Some(&garbled), now),
            RestorePointPlan::WillCreate
        );
    }

    #[test]
    fn fingerprints_cover_content_but_not_identity() {
        let a = finish(Vec::new(), false, RestorePointPlan::WillCreate);
        let b = finish(Vec::new(), false, RestorePointPlan::WillCreate);
        assert_ne!(a.id, b.id);
        assert_eq!(a.fingerprint, b.fingerprint);
        assert_eq!(a.fingerprint.len(), 64);
        let c = finish(Vec::new(), false, RestorePointPlan::Disabled);
        assert_ne!(a.fingerprint, c.fingerprint);
        assert_eq!(fingerprint(&a), a.fingerprint);
        assert!(a.needs_elevation);
        assert!(!finish(Vec::new(), true, RestorePointPlan::NotNeeded).needs_elevation);
    }

    #[test]
    fn confirmations_need_every_risk_and_restore_point_consent() {
        let item = PlanItem {
            kind: PlanItemKind::Install,
            candidate_id: None,
            history_id: None,
            title: "t".into(),
            devices: Vec::new(),
            also_affected: Vec::new(),
            from: None,
            to: no_driver(),
            install_method: InstallMethod::InfPackage,
            risks: vec![RiskFlag::BootCritical, RiskFlag::RebootLikely],
        };
        let plan = finish(vec![item], false, RestorePointPlan::Disabled);
        let ok = Confirmation {
            plan_id: plan.id.clone(),
            fingerprint: plan.fingerprint.clone(),
            acknowledged_risks: vec![RiskFlag::RebootLikely, RiskFlag::BootCritical],
            proceed_without_restore_point: true,
        };
        assert_eq!(check_confirmation(&plan, &ok), Ok(()));
        let code = |c: Confirmation| check_confirmation(&plan, &c).unwrap_err().code;
        assert_eq!(
            code(Confirmation {
                acknowledged_risks: vec![RiskFlag::BootCritical],
                ..ok.clone()
            }),
            ErrorCode::InvalidInput
        );
        assert_eq!(
            code(Confirmation {
                proceed_without_restore_point: false,
                ..ok.clone()
            }),
            ErrorCode::InvalidInput
        );
        assert_eq!(
            code(Confirmation {
                fingerprint: "0".repeat(64),
                ..ok.clone()
            }),
            ErrorCode::PlanChanged
        );
        assert_eq!(
            code(Confirmation {
                plan_id: PlanId::from("other"),
                ..ok
            }),
            ErrorCode::NotFound
        );
    }

    #[tokio::test]
    async fn install_plans_follow_the_plan_request_rule() {
        let device = nic_on_realtek();
        let mut sibling = nic();
        sibling.id = DeviceId::from(r"PCI\VEN_10EC&DEV_8168&SUBSYS_13B91462&REV_15\4&1&0&00E5");
        let mut pending = draft("pending");
        pending.matched_id = Some(device.hardware_ids[0].clone());
        let world = testkit::searched(
            vec![device.clone(), sibling.clone()],
            vec![FakeSource::new(SourceId::MicrosoftUpdateCatalog).with(&device, vec![pending])],
        )
        .await;
        let id = world.detail(&device.id).candidates[0].id.clone();
        let learned = HashMap::new();

        // A to-be-confirmed candidate: a dry run takes it, an install plan does not.
        let err = install_draft(
            world.plan_world(),
            std::slice::from_ref(&id),
            false,
            &learned,
        )
        .unwrap_err();
        assert_eq!(err.code, ErrorCode::InvalidInput);
        let d = install_draft(
            world.plan_world(),
            std::slice::from_ref(&id),
            true,
            &learned,
        )
        .unwrap();
        let item = &d.items[0];
        assert_eq!(item.kind, PlanItemKind::Install);
        assert_eq!(item.devices, vec![device.id.clone()]);
        // The sibling NIC shares the matched hardware ID.
        assert_eq!(item.also_affected, vec![sibling.id.clone()]);
        assert!(item.risks.contains(&RiskFlag::NetworkDrop));
        assert!(item.risks.contains(&RiskFlag::AffectsOtherDevices));
        assert!(item.risks.contains(&RiskFlag::FragileSource));
        assert_eq!(
            item.from.as_ref().unwrap().inf_name.as_deref(),
            Some("oem12.inf")
        );

        // Two candidates for one device, an unknown one, no candidates, no snapshot.
        let twice = install_draft(
            world.plan_world(),
            &[id.clone(), id.clone()],
            true,
            &learned,
        );
        assert_eq!(twice.unwrap_err().code, ErrorCode::InvalidInput);
        let unknown = install_draft(
            world.plan_world(),
            &[CandidateId::from("x")],
            true,
            &learned,
        );
        assert_eq!(unknown.unwrap_err().code, ErrorCode::NotFound);
        assert_eq!(
            install_draft(world.plan_world(), &[], true, &learned)
                .unwrap_err()
                .code,
            ErrorCode::InvalidInput
        );
        let empty = PlanWorld {
            snapshot: None,
            search: &world.search,
        };
        assert_eq!(
            install_draft(empty, std::slice::from_ref(&id), true, &learned)
                .unwrap_err()
                .code,
            ErrorCode::NotFound
        );
    }

    #[tokio::test]
    async fn learned_sets_and_boot_critical_devices_add_risks() {
        let mut device = nic_on_realtek();
        device.category = DeviceCategory::Storage;
        let mut other = nic();
        other.id = DeviceId::from(r"PCI\VEN_1022&DEV_43EE\1");
        other.hardware_ids = vec![r"PCI\VEN_1022&DEV_43EE".into()];
        other.compatible_ids = Vec::new();
        let mut d = draft("pkg");
        d.matched_id = Some(device.hardware_ids[0].clone());
        d.windows_rank = Some(dm_core::rank::DriverRank(0x00FF_0000));
        let world = testkit::searched(
            vec![device.clone(), other.clone()],
            vec![FakeSource::new(SourceId::MicrosoftUpdateCatalog).with(&device, vec![d])],
        )
        .await;
        let candidate = world.detail(&device.id).candidates[0].clone();
        assert!(candidate.is_installable(), "{candidate:?}");
        let learned = HashMap::from([(candidate.id.clone(), vec![other.id.clone()])]);
        let d = install_draft(
            world.plan_world(),
            std::slice::from_ref(&candidate.id),
            false,
            &learned,
        )
        .unwrap();
        let item = &d.items[0];
        assert_eq!(item.also_affected, vec![other.id.clone()]);
        assert_eq!(
            &item.risks[..3],
            [
                RiskFlag::BootCritical,
                RiskFlag::RebootLikely,
                RiskFlag::AffectsOtherDevices
            ]
        );
    }

    #[test]
    fn rollback_and_delete_backup_items() {
        let device = nic_on_realtek();
        let mut sibling = nic_on_realtek();
        sibling.id = DeviceId::from(r"PCI\VEN_10EC&DEV_8168\other");
        if let Some(d) = sibling.driver.as_mut() {
            d.inf_name = "OEM42.INF".into();
        }
        let snapshot = testkit::snapshot(vec![device.clone(), sibling.clone()]);
        let id = device.id.0.as_str();
        let mut with_backup = entry("h1", HistoryAction::Install, id);
        with_backup.from = Some(DriverSnapshot {
            signature: SignatureKind::Whql,
            ..driver_snapshot(device.driver.as_ref()).unwrap()
        });
        let mut no_backup = entry("h2", HistoryAction::Install, id);
        no_backup.backup_dir = None;
        no_backup.from = None;
        let entries = vec![
            with_backup.clone(),
            no_backup,
            reverting(
                "d1",
                HistoryAction::BackupDeleted,
                "h1",
                history::tests::installed(),
            ),
        ];

        let d = rollback_draft(Some(&snapshot), &entries, &HistoryId::from("h1")).unwrap();
        let item = &d.items[0];
        assert_eq!(item.kind, PlanItemKind::Rollback);
        assert_eq!(item.history_id, Some(HistoryId::from("h1")));
        assert!(item.also_affected.is_empty());
        assert_eq!(item.to, *with_backup.from.as_ref().unwrap());

        // Method 3 may run: the other device on the package is affected too.
        let d = rollback_draft(Some(&snapshot), &entries, &HistoryId::from("h2")).unwrap();
        assert_eq!(d.items[0].also_affected, vec![sibling.id.clone()]);
        assert!(d.items[0].risks.contains(&RiskFlag::AffectsOtherDevices));
        assert_eq!(d.items[0].to, no_driver());

        let code = |r: Result<Draft, AppError>| r.unwrap_err().code;
        assert_eq!(
            code(rollback_draft(
                Some(&snapshot),
                &entries,
                &HistoryId::from("d1")
            )),
            ErrorCode::InvalidInput
        );
        assert_eq!(
            code(rollback_draft(
                Some(&snapshot),
                &entries,
                &HistoryId::from("nope")
            )),
            ErrorCode::NotFound
        );
        let mut gone = entries.clone();
        gone[0].rollback = RollbackAvailability::Unavailable {
            reason: "already".into(),
        };
        assert_eq!(
            code(rollback_draft(
                Some(&snapshot),
                &gone,
                &HistoryId::from("h1")
            )),
            ErrorCode::InvalidInput
        );
        assert_eq!(
            code(rollback_draft(None, &entries, &HistoryId::from("h1"))),
            ErrorCode::NotFound
        );

        // h1's backup was deleted already; h2 has none.
        assert_eq!(
            code(delete_backup_draft(&entries, &HistoryId::from("h1"))),
            ErrorCode::InvalidInput
        );
        assert_eq!(
            code(delete_backup_draft(&entries, &HistoryId::from("h2"))),
            ErrorCode::InvalidInput
        );
        let fresh = vec![with_backup.clone()];
        let d = delete_backup_draft(&fresh, &HistoryId::from("h1")).unwrap();
        assert_eq!(d.items[0].kind, PlanItemKind::DeleteBackup);
        assert!(only_deletes(&d.items));
        assert!(d.items[0].risks.is_empty());

        // An install the helper recorded as failed after it changed the device (a failed
        // health check) can be rolled back; one it recorded as blocked cannot.
        let mut failed = with_backup.clone();
        failed.outcome = ItemOutcome::Failed(AppError::new(ErrorCode::InstallFailed, "health"));
        assert!(rollback_draft(Some(&snapshot), &[failed.clone()], &HistoryId::from("h1")).is_ok());
        failed.outcome = ItemOutcome::Blocked(AppError::new(ErrorCode::PlanChanged, "x"));
        assert_eq!(
            code(rollback_draft(
                Some(&snapshot),
                &[failed],
                &HistoryId::from("h1")
            )),
            ErrorCode::InvalidInput
        );

        // A removal is rolled back from its backup, on its own device only.
        let removed = HistoryEntry {
            action: HistoryAction::Remove,
            published_inf: None,
            package_added_by_job: false,
            to: None,
            ..with_backup
        };
        let d = rollback_draft(Some(&snapshot), &[removed], &HistoryId::from("h1")).unwrap();
        assert!(d.items[0].also_affected.is_empty());
        // A reinstall changed no version: there is nothing to go back to.
        let again = entry("h9", HistoryAction::Reinstall, id);
        assert_eq!(
            code(rollback_draft(
                Some(&snapshot),
                &[again],
                &HistoryId::from("h9")
            )),
            ErrorCode::InvalidInput
        );
    }

    fn inbox() -> StoreDriver {
        StoreDriver {
            inf_path: r"C:\Windows\INF\netinbox.inf".into(),
            package_inf: None,
            inf_section: None,
            description: None,
            provider: Some("Microsoft".into()),
            manufacturer: None,
            version: Some("10.0.0.1".parse().unwrap()),
            date: None,
            rank: dm_core::rank::DriverRank(0x00FF_2000),
            matched_id: None,
            installed: false,
            excluded: false,
            signature: None,
        }
    }

    #[test]
    fn removals_list_every_device_on_the_package_and_what_comes_next() {
        let device = nic_on_realtek();
        let inf = device.driver.as_ref().unwrap().inf_name.clone();
        let mut sibling = nic_on_realtek();
        sibling.id = DeviceId::from(r"PCI\VEN_10EC&DEV_8168\other");
        sibling.driver.as_mut().unwrap().inf_name = inf.to_uppercase();
        let mut unplugged = nic_on_realtek();
        unplugged.id = DeviceId::from(r"PCI\VEN_10EC&DEV_8168\gone");
        unplugged.state.present = false;
        let snapshot = testkit::snapshot(vec![device.clone(), sibling.clone(), unplugged]);

        let target = driver_target(Some(&snapshot), &device.id).unwrap();
        assert_eq!(target.others.len(), 1);
        let d = remove_draft(&target, &[Some(inbox()), Some(inbox())]).unwrap();
        let item = &d.items[0];
        assert_eq!(item.kind, PlanItemKind::Remove);
        assert_eq!(item.also_affected, vec![sibling.id.clone()]);
        assert_eq!(item.to.inf_name.as_deref(), Some("netinbox.inf"));
        assert_eq!(
            item.risks,
            [RiskFlag::MayLoseNetwork, RiskFlag::AffectsOtherDevices]
        );
        assert_eq!(
            d.work,
            [Work::Remove(RemoveOrder {
                device: device.id.clone(),
                inf_name: inf,
                also_affected: vec![sibling.id],
                acknowledged_risks: Vec::new(),
            })]
        );

        // One device without another driver is enough for the risk.
        let d = remove_draft(&target, &[Some(inbox()), None]).unwrap();
        assert_eq!(d.items[0].risks[0], RiskFlag::NoOtherDriver);
        let d = remove_draft(&target, &[None, Some(inbox())]).unwrap();
        assert_eq!(d.items[0].to, no_driver());
        assert_eq!(d.items[0].risks[0], RiskFlag::NoOtherDriver);
    }

    #[test]
    fn removals_are_refused_where_they_could_do_harm() {
        let code = |r: Result<Draft, AppError>| r.unwrap_err().code;
        let mut disk = nic_on_realtek();
        disk.category = DeviceCategory::Storage;
        let snapshot = testkit::snapshot(vec![disk.clone()]);
        let target = driver_target(Some(&snapshot), &disk.id).unwrap();
        // Boot-critical: only with another driver to take over.
        assert_eq!(
            code(remove_draft(&target, &[None])),
            ErrorCode::NotSupported
        );
        let d = remove_draft(&target, &[Some(inbox())]).unwrap();
        assert_eq!(
            d.items[0].risks,
            [RiskFlag::BootCritical, RiskFlag::RebootLikely]
        );

        // In-box: never removed, but reinstalled.
        let mut inbox_device = nic_on_realtek();
        inbox_device.driver.as_mut().unwrap().inf_name = "netinbox.inf".into();
        let snapshot = testkit::snapshot(vec![inbox_device.clone()]);
        let target = driver_target(Some(&snapshot), &inbox_device.id).unwrap();
        assert_eq!(
            code(remove_draft(&target, &[Some(inbox())])),
            ErrorCode::NotSupported
        );
        let reinstall = reinstall_draft(&target);
        assert_eq!(
            reinstall.is_ok(),
            target.driver.version.is_some() && target.driver.date.is_some()
        );

        let refused = |snapshot: &InventorySnapshot, id: &DeviceId| {
            driver_target(Some(snapshot), id).err().unwrap().code
        };
        let mut managed = snapshot.clone();
        managed.system.managed = true;
        assert_eq!(
            refused(&managed, &inbox_device.id),
            ErrorCode::ManagedByPolicy
        );
        let mut read_only = snapshot.clone();
        read_only.system.read_only = true;
        assert_eq!(
            refused(&read_only, &inbox_device.id),
            ErrorCode::NotSupported
        );
        let mut firmware = snapshot.clone();
        firmware.devices[0].device.category = DeviceCategory::Firmware;
        assert_eq!(
            refused(&firmware, &inbox_device.id),
            ErrorCode::NotSupported
        );
        let mut bare = snapshot.clone();
        bare.devices[0].device.driver = None;
        assert_eq!(refused(&bare, &inbox_device.id), ErrorCode::InvalidInput);
        assert_eq!(
            refused(&snapshot, &DeviceId::from("X")),
            ErrorCode::NotFound
        );
    }

    #[test]
    fn a_reinstall_keeps_the_version_and_touches_one_device() {
        let mut device = nic_on_realtek();
        let driver = device.driver.as_mut().unwrap();
        driver.version = Some("1.2.3.4".parse().unwrap());
        driver.date = dm_core::version::DriverDate::new(2024, 1, 2);
        let mut sibling = device.clone();
        sibling.id = DeviceId::from(r"PCI\VEN_10EC&DEV_8168\other");
        let snapshot = testkit::snapshot(vec![device.clone(), sibling]);
        let target = driver_target(Some(&snapshot), &device.id).unwrap();
        let d = reinstall_draft(&target).unwrap();
        let item = &d.items[0];
        assert_eq!(item.kind, PlanItemKind::Reinstall);
        assert_eq!(item.from.as_ref(), Some(&item.to));
        assert!(item.also_affected.is_empty());
        assert_eq!(item.risks, [RiskFlag::NetworkDrop]);

        let mut undated = snapshot.clone();
        undated.devices[0].device.driver.as_mut().unwrap().date = None;
        let target = driver_target(Some(&undated), &device.id).unwrap();
        assert_eq!(
            reinstall_draft(&target).unwrap_err().code,
            ErrorCode::NotSupported
        );
    }
}
