//! The whole job flow with fakes for every Windows service.

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::{Mutex, atomic::AtomicBool},
};

use dm_core::{
    error::{ErrorCode, InstallError, PlatformError, VerifyError},
    helper_proto::{
        DeleteBackupOrder, FileDigest, HELPER_PROTOCOL_VERSION, HelperItem, HelperJob,
        InstallOrder, ReinstallOrder, RemoveOrder, RollbackOrder, VendorInstallOrder,
    },
    history::{HistoryAction, HistoryEntry},
    ids::{CandidateId, DeviceId, HistoryId, JobId, SourceId},
    ipc::RestoreStatus,
    job::{InstallReport, ItemOutcome, JobEvent, LogLevel},
    plan::{DriverSnapshot, RiskFlag},
    platform::{
        Budget, DriverInstaller, DriverStoreSearch, OracleMatch, PackageVerification,
        PackageVerifier, RankingOracle, RestorePointStart, RestorePoints, RollbackMethod,
        StoreDriver,
    },
    rank::DriverRank,
    signature::{SignatureInfo, SignatureKind},
    system::UpdatePolicy,
    version::{DriverDate, DriverVersion},
};

use crate::{
    datadir::{self, Layout, tests::FakeFs},
    dialog::{Compared, DialogText, ItemSummary},
    flow::{self, Deps},
    history,
    stage::tests::{MemFiles, sha},
    system::{DeviceFacts, HelperSystem, InfFacts},
};

const GPU: &str = r"PCI\VEN_10DE&DEV_2484\4&1";
const AUDIO: &str = r"HDAUDIO\FUNC_01&VEN_10DE\5&2";
const DISK: &str = r"SCSI\DISK&VEN_X\6&3";
const JOB: &str = "0b0e7a8e-6c2f-4c39-8d1a-3f5e2b7c9d10";
const SRC: &str = r"C:\Users\u\AppData\Local\DriverManager\work\j\pkg";

fn dev(id: &str) -> DeviceId {
    DeviceId(id.into())
}

fn facts(name: &str, class: &str, inf: &str, version: [u16; 4]) -> DeviceFacts {
    DeviceFacts {
        name: name.into(),
        class: Some(class.into()),
        inf_name: Some(inf.into()),
        provider: Some("Contoso".into()),
        version: Some(DriverVersion(version)),
        date: DriverDate::new(2023, 1, 1),
        rank: Some(DriverRank(0x00FF_2001)),
        problem: None,
    }
}

struct World {
    devices: Mutex<BTreeMap<String, DeviceFacts>>,
    policy: UpdatePolicy,
    confirm: Result<bool, String>,
    dialogs: Mutex<Vec<DialogText>>,
    ids: Mutex<u32>,
    inf: InfFacts,
    /// Devices the package ranks better for.
    better_for: Vec<String>,
    /// What `install` moves, and what problem the device then reports.
    install_moves: Vec<String>,
    install_result: Mutex<Option<InstallError>>,
    after_problem: Option<u32>,
    /// `None`: System Protection is off.
    restore: Option<RestorePointStart>,
    calls: Mutex<Vec<String>>,
    store_has_other: bool,
    /// The published copy of the staged INF in the store, if any (`published_copy`).
    store: Mutex<Option<String>>,
    /// Whether the install report names the published package.
    report_name: bool,
    /// An error `install` returns after it moved the devices.
    error_after_moving: Mutex<Option<InstallError>>,
    /// A failed install (`install_result`) still left the package in the store.
    failure_stages: bool,
    /// The device list cannot be read once `install` ran.
    read_fails_after_install: bool,
    installed: Mutex<bool>,
    /// Devices the oracle cannot rank; `vanishes` also leaves while it is ranked.
    oracle_fails_for: Vec<String>,
    vanishes: Option<String>,
    /// Published INFs whose export fails.
    export_fails_for: Option<String>,
    /// The catalog signature the verifier finds.
    signature: SignatureKind,
    /// `DriverVer` of an exported backup INF (`x.inf`).
    backup_inf: InfFacts,
    /// BEGIN does not return in time.
    restore_timeout: bool,
    /// What `remove_package` answers: whether a restart is needed, or a failure that left
    /// every device where it was.
    remove_result: Result<bool, ()>,
    /// The problem code devices report after a removal without another driver.
    problem_after_removal: Option<u32>,
}

impl World {
    fn new() -> Self {
        let mut devices = BTreeMap::new();
        devices.insert(
            GPU.into(),
            facts("GPU", "Display", "oem3.inf", [30, 0, 0, 1]),
        );
        devices.insert(
            AUDIO.into(),
            facts("HDMI Audio", "MEDIA", "oem3.inf", [30, 0, 0, 1]),
        );
        devices.insert(
            DISK.into(),
            facts("Disk", "DiskDrive", "disk.inf", [10, 0, 0, 1]),
        );
        Self {
            devices: Mutex::new(devices),
            policy: UpdatePolicy::default(),
            confirm: Ok(true),
            dialogs: Mutex::default(),
            ids: Mutex::new(0),
            inf: InfFacts {
                provider: Some("Contoso".into()),
                version: DriverVersion([31, 0, 15, 5222]),
                date: DriverDate::new(2024, 3, 9).expect("date"),
            },
            better_for: vec![GPU.into()],
            install_moves: vec![GPU.into()],
            install_result: Mutex::new(None),
            after_problem: None,
            restore: Some(RestorePointStart {
                sequence: 42,
                reused: false,
            }),
            calls: Mutex::default(),
            store_has_other: true,
            store: Mutex::default(),
            report_name: true,
            error_after_moving: Mutex::default(),
            failure_stages: false,
            read_fails_after_install: false,
            installed: Mutex::new(false),
            oracle_fails_for: vec![],
            vanishes: None,
            export_fails_for: None,
            signature: SignatureKind::Whql,
            backup_inf: InfFacts {
                provider: Some("Contoso".into()),
                version: DriverVersion([30, 0, 0, 1]),
                date: DriverDate::new(2023, 1, 1).expect("date"),
            },
            restore_timeout: false,
            remove_result: Ok(false),
            problem_after_removal: None,
        }
    }
    fn call(&self, s: impl Into<String>) {
        self.calls.lock().expect("lock").push(s.into());
    }
    fn calls(&self) -> Vec<String> {
        self.calls.lock().expect("lock").clone()
    }
}

impl HelperSystem for World {
    fn update_policy(&self) -> UpdatePolicy {
        self.policy.clone()
    }
    fn work_root(&self) -> Result<PathBuf, String> {
        Ok(PathBuf::from(
            r"C:\Users\u\AppData\Local\DriverManager\work",
        ))
    }
    fn full_source_path(&self, raw: &str) -> Result<PathBuf, String> {
        Ok(PathBuf::from(raw))
    }
    fn device(&self, id: &DeviceId) -> Option<DeviceFacts> {
        self.devices.lock().expect("lock").get(&id.0).cloned()
    }
    fn present_devices(&self) -> Result<Vec<(DeviceId, Option<String>)>, String> {
        if self.read_fails_after_install && *self.installed.lock().expect("lock") {
            return Err("CM_Get_Device_ID_List failed".into());
        }
        Ok(self
            .devices
            .lock()
            .expect("lock")
            .iter()
            .map(|(k, f)| (dev(k), f.inf_name.clone()))
            .collect())
    }
    fn installed_signature(&self, _inf_name: &str) -> SignatureKind {
        SignatureKind::Whql
    }
    fn inf_facts(&self, inf: &Path) -> Result<InfFacts, VerifyError> {
        Ok(if inf.file_name().is_some_and(|n| n == "x.inf") {
            self.backup_inf.clone()
        } else {
            self.inf.clone()
        })
    }
    fn published_copy(&self, _inf: &Path) -> Option<String> {
        self.store.lock().expect("lock").clone()
    }
    fn find_inf(&self, dir: &Path) -> Option<PathBuf> {
        Some(dir.join("x.inf"))
    }
    fn confirm(&self, text: &DialogText) -> Result<bool, String> {
        self.dialogs.lock().expect("lock").push(text.clone());
        self.confirm.clone()
    }
    fn now(&self) -> String {
        "2026-12-15T10:00:00Z".into()
    }
    fn new_uuid(&self) -> String {
        let mut n = self.ids.lock().expect("lock");
        *n += 1;
        format!("00000000-0000-4000-8000-{:012x}", *n)
    }
}

impl PackageVerifier for World {
    fn verify_file(&self, _path: &Path) -> Result<SignatureInfo, VerifyError> {
        unreachable!("the helper verifies packages, not files")
    }
    fn verify_driver_package(
        &self,
        inf_path: &Path,
        _allow: bool,
    ) -> Result<PackageVerification, VerifyError> {
        self.call("verify");
        Ok(PackageVerification {
            inf_path: inf_path.to_path_buf(),
            catalog_path: inf_path.with_extension("cat"),
            catalog_signature: SignatureInfo {
                kind: self.signature,
                signer: Some("Microsoft Windows Hardware Compatibility Publisher".into()),
                issuer: None,
                cert_sha256: None,
                signed_at: None,
                ekus: vec![],
            },
            files: vec![],
        })
    }
}

impl RankingOracle for World {
    fn rank(&self, device: &DeviceId, _inf: &Path) -> Result<Option<OracleMatch>, PlatformError> {
        if self.vanishes.as_deref() == Some(device.0.as_str()) {
            self.devices.lock().expect("lock").remove(&device.0);
        }
        if self.oracle_fails_for.contains(&device.0)
            || self.vanishes.as_deref() == Some(device.0.as_str())
        {
            return Err(PlatformError {
                api: "SetupDiBuildDriverInfoList",
                code: 5,
                message: "access denied".into(),
            });
        }
        Ok(Some(OracleMatch {
            // Better rank than the installed 0x00FF2001 for the chosen devices only.
            rank: DriverRank(if self.better_for.contains(&device.0) {
                0x00FF_0001
            } else {
                0x00FF_3001
            }),
            matched_id: "x".into(),
            version: Some(self.inf.version),
            date: Some(self.inf.date),
            provider: self.inf.provider.clone(),
        }))
    }
}

impl DriverStoreSearch for World {
    fn compatible_drivers(
        &self,
        _device: &DeviceId,
        _budget: &Budget,
    ) -> Result<Vec<StoreDriver>, PlatformError> {
        Ok(if self.store_has_other {
            vec![StoreDriver {
                inf_path: PathBuf::from(r"C:\Windows\INF\display.inf"),
                package_inf: None,
                inf_section: None,
                description: None,
                provider: None,
                manufacturer: None,
                version: None,
                date: None,
                rank: DriverRank(0x00FF_3001),
                matched_id: None,
                installed: false,
                excluded: false,
                signature: None,
            }]
        } else {
            vec![]
        })
    }
}

impl RestorePoints for World {
    fn status(&self) -> Result<RestoreStatus, PlatformError> {
        unreachable!("the app reads the status")
    }
    fn begin(&self, description: &str) -> Result<RestorePointStart, InstallError> {
        self.call(format!("begin {description}"));
        if self.restore_timeout {
            return Err(InstallError::RestorePoint(PlatformError {
                api: "SRSetRestorePointW",
                code: 1460,
                message: "may still be pending".into(),
            }));
        }
        self.restore.ok_or(InstallError::RestorePointDisabled)
    }
    fn end(&self, sequence: i64, committed: bool) -> Result<(), InstallError> {
        self.call(format!("end {sequence} {committed}"));
        Ok(())
    }
}

impl DriverInstaller for World {
    fn export_package(
        &self,
        published_inf: &str,
        dest_dir: &Path,
    ) -> Result<PathBuf, InstallError> {
        self.call(format!("export {published_inf}"));
        if self.export_fails_for.as_deref() == Some(published_inf) {
            return Err(InstallError::Install(PlatformError {
                api: "pnputil /export-driver",
                code: 1,
                message: "export failed".into(),
            }));
        }
        Ok(dest_dir.join(published_inf))
    }
    fn install(&self, _inf: &Path, _devices: &[DeviceId]) -> Result<InstallReport, InstallError> {
        self.call("install");
        if let Some(e) = self.install_result.lock().expect("lock").take() {
            if self.failure_stages {
                *self.store.lock().expect("lock") = Some("oem9.inf".into());
            }
            return Err(e);
        }
        *self.installed.lock().expect("lock") = true;
        *self.store.lock().expect("lock") = Some("oem9.inf".into());
        let mut devices = self.devices.lock().expect("lock");
        for id in &self.install_moves {
            let f = devices.get_mut(id).expect("device");
            f.inf_name = Some("oem9.inf".into());
            f.version = Some(self.inf.version);
            f.problem = self.after_problem;
        }
        if let Some(e) = self.error_after_moving.lock().expect("lock").take() {
            return Err(e);
        }
        if !self.report_name {
            // What dm-windows reports when SetupCopyOEMInfW or the second device read
            // failed after DiInstallDriverW succeeded.
            return Ok(InstallReport {
                published_inf: None,
                devices_updated: vec![],
                also_updated: vec![],
                reboot_required: true,
            });
        }
        Ok(InstallReport {
            published_inf: Some("oem9.inf".into()),
            devices_updated: self
                .install_moves
                .iter()
                .filter(|d| d.as_str() == GPU)
                .map(|d| dev(d))
                .collect(),
            also_updated: self
                .install_moves
                .iter()
                .filter(|d| d.as_str() != GPU)
                .map(|d| dev(d))
                .collect(),
            reboot_required: false,
        })
    }
    fn rollback(
        &self,
        device: &DeviceId,
        method: &RollbackMethod,
    ) -> Result<InstallReport, InstallError> {
        self.call(format!("rollback {method:?}"));
        let mut devices = self.devices.lock().expect("lock");
        let f = devices.get_mut(&device.0).expect("device");
        f.inf_name = Some("oem3.inf".into());
        f.version = Some(DriverVersion([30, 0, 0, 1]));
        Ok(InstallReport {
            published_inf: Some("oem3.inf".into()),
            devices_updated: vec![device.clone()],
            also_updated: vec![],
            reboot_required: false,
        })
    }
    fn delete_package(&self, published_inf: &str, uninstall: bool) -> Result<(), InstallError> {
        self.call(format!("delete {published_inf} {uninstall}"));
        Ok(())
    }
    fn remove_package(&self, published_inf: &str) -> Result<bool, InstallError> {
        self.call(format!("remove {published_inf}"));
        let Ok(reboot) = self.remove_result else {
            return Err(InstallError::Install(PlatformError {
                api: "DiUninstallDriverW",
                code: 5,
                message: "access denied".into(),
            }));
        };
        *self.store.lock().expect("lock") = None;
        for f in self.devices.lock().expect("lock").values_mut() {
            if f.inf_name.as_deref() == Some(published_inf) {
                if self.store_has_other {
                    f.inf_name = Some("display.inf".into());
                    f.version = Some(DriverVersion([10, 0, 0, 1]));
                } else {
                    f.inf_name = None;
                    f.version = None;
                    f.date = None;
                    f.provider = None;
                }
                f.problem = self.problem_after_removal;
            }
        }
        Ok(reboot)
    }
    fn reinstall(
        &self,
        device: &DeviceId,
        inf_name: &str,
        version: DriverVersion,
        date: DriverDate,
    ) -> Result<bool, InstallError> {
        self.call(format!(
            "reinstall {} {inf_name} {version} {date}",
            device.0
        ));
        let mut devices = self.devices.lock().expect("lock");
        devices.get_mut(&device.0).expect("device").problem = self.after_problem;
        Ok(false)
    }
}

/// A temp folder holding a real `history.jsonl`; staging and backups live in `FakeFs`.
struct Env {
    root: PathBuf,
    layout: Layout,
    fs: FakeFs,
    files: MemFiles,
    digests: Vec<FileDigest>,
}

impl Env {
    fn new() -> Self {
        let root = std::env::temp_dir().join(format!("dm-flow-{}", uuid::Uuid::new_v4()));
        let layout = Layout::under(&root);
        std::fs::create_dir_all(&layout.root).expect("root");
        std::fs::write(layout.history(), b"").expect("history");
        let fs = FakeFs::default();
        datadir::ensure_for_job(&fs, &layout).expect("fake data folder");
        let (files, digests) = crate::stage::tests::package(Path::new(SRC));
        Self {
            root,
            layout,
            fs,
            files,
            digests,
        }
    }

    fn run(
        &self,
        world: &World,
        job: &HelperJob,
    ) -> (dm_core::helper_proto::HelperResult, Vec<JobEvent>) {
        // Each helper run stages into a fresh folder; the memory files model that.
        self.files.written.borrow_mut().clear();
        let deps = Deps {
            system: world,
            verifier: world,
            oracle: world,
            store: world,
            restore: world,
            installer: world,
            files: &self.files,
            fs: &self.fs,
            layout: &self.layout,
        };
        let mut events = Vec::new();
        let result = flow::run_job(&deps, job, &mut |e| events.push(e), &AtomicBool::new(false));
        (result, events)
    }

    fn history(&self) -> Vec<HistoryEntry> {
        history::read(&self.layout.history()).expect("history")
    }

    fn install(&self) -> InstallOrder {
        InstallOrder {
            candidate_id: CandidateId("cand".into()),
            source_dir: SRC.into(),
            inf: r"x64\a.inf".into(),
            files: self.digests.clone(),
            devices: vec![dev(GPU)],
            also_affected: vec![],
            // The GPU is a display device: the plan showed that risk.
            acknowledged_risks: vec![RiskFlag::DisplayFlicker],
            expected_version: DriverVersion([31, 0, 15, 5222]),
            expected_date: DriverDate::new(2024, 3, 9).expect("date"),
            source: SourceId::Nvidia,
            package_sha256: sha(b"package"),
        }
    }
}

impl Drop for Env {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn job(items: Vec<HelperItem>) -> HelperJob {
    HelperJob {
        protocol: HELPER_PROTOCOL_VERSION,
        job_id: JobId(JOB.into()),
        restore_point_description: "Driver Manager: GPU".into(),
        language: dm_core::lang::Language::Tr,
        proceed_without_restore_point: false,
        items,
    }
}

/// The removal of the GPU's driver, which the audio device shares.
fn remove() -> RemoveOrder {
    RemoveOrder {
        device: dev(GPU),
        inf_name: "OEM3.inf".into(),
        also_affected: vec![dev(AUDIO)],
        acknowledged_risks: vec![RiskFlag::DisplayFlicker, RiskFlag::AffectsOtherDevices],
    }
}

fn reinstall(device: &str, inf: &str, risks: Vec<RiskFlag>) -> HelperItem {
    HelperItem::Reinstall(ReinstallOrder {
        device: dev(device),
        inf_name: inf.into(),
        acknowledged_risks: risks,
    })
}

fn changes(world: &World) -> Vec<String> {
    world
        .calls()
        .into_iter()
        .filter(|c| c.starts_with("remove") || c.starts_with("reinstall"))
        .collect()
}

#[test]
fn a_removal_backs_up_removes_and_can_be_rolled_back() {
    let env = Env::new();
    let world = World::new();
    let (result, _) = env.run(&world, &job(vec![HelperItem::Remove(remove())]));
    assert!(
        matches!(&result.outcomes[0], ItemOutcome::Installed(r)
            if r.devices_updated == [dev(GPU)] && r.also_updated == [dev(AUDIO)]),
        "{result:?}"
    );
    assert_eq!(
        world.calls(),
        [
            "begin Driver Manager: GPU",
            "export oem3.inf",
            "export oem3.inf",
            "remove oem3.inf",
            "end 42 true"
        ]
    );
    let dialog = world.dialogs.lock().expect("lock")[0].clone();
    assert!(dialog.details.contains("Contoso 30.0.0.1"));
    assert!(dialog.details.contains("HDMI Audio"));

    // One entry per device, each with its own backup.
    let history = env.history();
    assert_eq!(history.len(), 2);
    for (e, id) in history.iter().zip([GPU, AUDIO]) {
        assert_eq!(e.action, HistoryAction::Remove);
        assert_eq!(e.device_id, dev(id));
        assert_eq!(
            e.from.as_ref().and_then(|f| f.inf_name.as_deref()),
            Some("oem3.inf")
        );
        assert_eq!(
            e.to.as_ref().and_then(|t| t.inf_name.as_deref()),
            Some("display.inf")
        );
        assert_eq!(e.published_inf, None);
        assert_eq!(
            e.backup_dir.as_deref(),
            Some(env.layout.backup(&e.id.0).display().to_string().as_str())
        );
    }

    let rollback = HelperItem::Rollback(RollbackOrder {
        history_id: history[0].id.clone(),
        device: dev(GPU),
        also_affected: vec![],
        acknowledged_risks: vec![RiskFlag::DisplayFlicker],
    });
    // A fresh fake counts its IDs from 1 again: keep using this one.
    let (result, _) = env.run(&world, &job(vec![rollback]));
    assert!(
        matches!(&result.outcomes[0], ItemOutcome::RolledBack(_)),
        "{result:?}"
    );
    assert!(
        world
            .calls()
            .iter()
            .any(|c| c.starts_with("rollback ExportedPackage"))
    );
}

#[test]
fn a_removal_must_match_the_plan() {
    let env = Env::new();
    let refused = |world: &World, order: RemoveOrder| {
        let (result, _) = env.run(world, &job(vec![HelperItem::Remove(order)]));
        assert!(changes(world).is_empty(), "{:?}", world.calls());
        assert!(matches!(&result.outcomes[0], ItemOutcome::Blocked(_)));
        code(&result.outcomes[0])
    };
    let world = World::new();
    // The audio device shares the package, and the plan did not show it.
    let hidden = RemoveOrder {
        also_affected: vec![],
        ..remove()
    };
    assert_eq!(refused(&world, hidden), Some(ErrorCode::PlanChanged));
    let extra = RemoveOrder {
        also_affected: vec![dev(AUDIO), dev(DISK)],
        ..remove()
    };
    assert_eq!(refused(&world, extra), Some(ErrorCode::PlanChanged));
    let other_inf = RemoveOrder {
        inf_name: "oem4.inf".into(),
        ..remove()
    };
    assert_eq!(refused(&world, other_inf), Some(ErrorCode::PlanChanged));
    let unacknowledged = RemoveOrder {
        acknowledged_risks: vec![RiskFlag::DisplayFlicker],
        ..remove()
    };
    assert_eq!(
        refused(&world, unacknowledged),
        Some(ErrorCode::PlanChanged)
    );
    let gone = RemoveOrder {
        device: dev(r"PCI\GONE\1"),
        ..remove()
    };
    assert_eq!(refused(&world, gone), Some(ErrorCode::NotFound));
    let inbox = RemoveOrder {
        device: dev(DISK),
        inf_name: "disk.inf".into(),
        also_affected: vec![],
        acknowledged_risks: vec![RiskFlag::BootCritical, RiskFlag::RebootLikely],
    };
    assert_eq!(refused(&world, inbox), Some(ErrorCode::NotSupported));

    // No other driver: the plan must have said so.
    let mut bare = World::new();
    bare.store_has_other = false;
    assert_eq!(refused(&bare, remove()), Some(ErrorCode::PlanChanged));

    // A device Windows needs to start is refused even then.
    bare.devices.lock().expect("lock").insert(
        DISK.into(),
        facts("Disk", "SCSIAdapter", "oem7.inf", [1, 0, 0, 0]),
    );
    let disk = RemoveOrder {
        device: dev(DISK),
        inf_name: "oem7.inf".into(),
        also_affected: vec![],
        acknowledged_risks: vec![
            RiskFlag::BootCritical,
            RiskFlag::RebootLikely,
            RiskFlag::NoOtherDriver,
        ],
    };
    assert_eq!(refused(&bare, disk), Some(ErrorCode::NotSupported));

    let mut firmware = World::new();
    firmware
        .devices
        .get_mut()
        .expect("lock")
        .get_mut(GPU)
        .expect("device")
        .class = Some("Firmware".into());
    assert_eq!(refused(&firmware, remove()), Some(ErrorCode::NotSupported));

    let mut managed = World::new();
    managed.policy.exclude_wu_drivers = true;
    assert_eq!(
        refused(&managed, remove()),
        Some(ErrorCode::ManagedByPolicy)
    );
    assert!(env.history().is_empty());
}

#[test]
fn a_removal_may_leave_a_device_without_a_driver() {
    let env = Env::new();
    let mut world = World::new();
    world.store_has_other = false;
    // "No driver" is what the user agreed to, not a failure.
    world.problem_after_removal = Some(28);
    let mut order = remove();
    order.acknowledged_risks.push(RiskFlag::NoOtherDriver);
    let (result, _) = env.run(&world, &job(vec![HelperItem::Remove(order)]));
    assert!(
        matches!(&result.outcomes[0], ItemOutcome::Installed(_)),
        "{result:?}"
    );
    assert!(env.history().iter().all(|e| e.to.is_none()));

    // With another driver, a device that stops working is a failure, and is recorded.
    let env = Env::new();
    let mut world = World::new();
    world.problem_after_removal = Some(43);
    let (result, _) = env.run(&world, &job(vec![HelperItem::Remove(remove())]));
    assert_eq!(code(&result.outcomes[0]), Some(ErrorCode::InstallFailed));
    assert_eq!(env.history().len(), 2);
    assert_eq!(backup_dirs(&env).len(), 2);
}

#[test]
fn a_failed_removal_keeps_backups_only_when_something_may_have_changed() {
    // No backup, no removal.
    let env = Env::new();
    let mut world = World::new();
    world.export_fails_for = Some("oem3.inf".into());
    let (result, _) = env.run(&world, &job(vec![HelperItem::Remove(remove())]));
    assert_eq!(code(&result.outcomes[0]), Some(ErrorCode::InstallFailed));
    assert!(changes(&world).is_empty());
    assert!(backup_dirs(&env).is_empty());
    assert!(env.history().is_empty());

    // Windows refused, and the package is still in the store: nothing changed.
    let mut world = World::new();
    world.remove_result = Err(());
    *world.store.get_mut().expect("lock") = Some("oem3.inf".into());
    let (result, _) = env.run(&world, &job(vec![HelperItem::Remove(remove())]));
    assert_eq!(code(&result.outcomes[0]), Some(ErrorCode::InstallFailed));
    assert!(backup_dirs(&env).is_empty());
    assert!(env.history().is_empty());

    // The same failure with the package gone: the backups are all that is left of it.
    *world.store.get_mut().expect("lock") = None;
    let (result, _) = env.run(&world, &job(vec![HelperItem::Remove(remove())]));
    assert_eq!(code(&result.outcomes[0]), Some(ErrorCode::InstallFailed));
    assert_eq!(backup_dirs(&env).len(), 2);
    assert_eq!(env.history().len(), 2);
}

#[test]
fn a_reinstall_changes_one_device_and_records_it() {
    let env = Env::new();
    let world = World::new();
    let flicker = vec![RiskFlag::DisplayFlicker];
    let (result, _) = env.run(
        &world,
        &job(vec![
            reinstall(GPU, "oem3.inf", flicker.clone()),
            // In-box drivers too.
            reinstall(
                DISK,
                "disk.inf",
                vec![RiskFlag::BootCritical, RiskFlag::RebootLikely],
            ),
        ]),
    );
    assert!(
        result
            .outcomes
            .iter()
            .all(|o| matches!(o, ItemOutcome::Installed(_))),
        "{result:?}"
    );
    assert_eq!(
        changes(&world),
        [
            format!("reinstall {GPU} oem3.inf 30.0.0.1 2023-01-01"),
            format!("reinstall {DISK} disk.inf 10.0.0.1 2023-01-01"),
        ]
    );
    let history = env.history();
    assert_eq!(history.len(), 2);
    assert_eq!(history[0].action, HistoryAction::Reinstall);
    assert_eq!(history[0].from, history[0].to);
    assert!(backup_dirs(&env).is_empty());
    // There is nothing to go back to.
    let rollback = HelperItem::Rollback(RollbackOrder {
        history_id: history[0].id.clone(),
        device: dev(GPU),
        also_affected: vec![],
        acknowledged_risks: flicker.clone(),
    });
    let (result, _) = env.run(&world, &job(vec![rollback]));
    assert_eq!(code(&result.outcomes[0]), Some(ErrorCode::InvalidInput));

    // Another driver than planned, a missing acknowledgement, no known version.
    for (item, want) in [
        (
            reinstall(GPU, "oem9.inf", flicker.clone()),
            ErrorCode::PlanChanged,
        ),
        (reinstall(GPU, "oem3.inf", vec![]), ErrorCode::PlanChanged),
    ] {
        let world = World::new();
        let (result, _) = env.run(&world, &job(vec![item]));
        assert_eq!(code(&result.outcomes[0]), Some(want));
        assert!(changes(&world).is_empty());
    }
    let mut unknown = World::new();
    let device = unknown.devices.get_mut().expect("lock");
    device.get_mut(GPU).expect("device").version = None;
    let (result, _) = env.run(
        &unknown,
        &job(vec![reinstall(GPU, "oem3.inf", flicker.clone())]),
    );
    assert_eq!(code(&result.outcomes[0]), Some(ErrorCode::NotSupported));

    // The device still fails afterwards.
    let mut world = World::new();
    world.after_problem = Some(43);
    let (result, _) = env.run(&world, &job(vec![reinstall(GPU, "oem3.inf", flicker)]));
    assert_eq!(code(&result.outcomes[0]), Some(ErrorCode::InstallFailed));
}

fn code(outcome: &ItemOutcome) -> Option<ErrorCode> {
    match outcome {
        ItemOutcome::Blocked(e) | ItemOutcome::Failed(e) => Some(e.code),
        _ => None,
    }
}

#[test]
fn an_install_runs_every_step_in_order() {
    let env = Env::new();
    let world = World::new();
    let (result, events) = env.run(&world, &job(vec![HelperItem::Install(env.install())]));
    assert!(
        matches!(&result.outcomes[0], ItemOutcome::Installed(r) if r.devices_updated == [dev(GPU)]),
        "{result:?}"
    );
    assert_eq!(result.restore_point_sequence, Some(42));
    assert!(!result.restore_point_reused);
    assert_eq!(
        world.calls(),
        [
            "verify",
            "begin Driver Manager: GPU",
            "export oem3.inf",
            "install",
            "end 42 true"
        ]
    );
    assert_eq!(world.dialogs.lock().expect("lock").len(), 1);
    assert!(
        world.dialogs.lock().expect("lock")[0]
            .details
            .contains("Kur: Contoso 31.0.15.5222")
    );
    assert!(
        matches!(events.last(), Some(JobEvent::ItemDone(d)) if d.candidate == Some(CandidateId("cand".into())))
    );

    let history = env.history();
    assert_eq!(history.len(), 1);
    let e = &history[0];
    assert_eq!(e.action, HistoryAction::Install);
    assert_eq!(e.device_id, dev(GPU));
    assert_eq!(e.published_inf.as_deref(), Some("oem9.inf"));
    assert!(e.package_added_by_job);
    assert_eq!(e.restore_point_sequence, Some(42));
    assert_eq!(e.source, Some(SourceId::Nvidia));
    assert_eq!(
        e.from.as_ref().and_then(|f| f.inf_name.as_deref()),
        Some("oem3.inf")
    );
    assert_eq!(
        e.to.as_ref().map(|t| t.signature),
        Some(SignatureKind::Whql)
    );
    // The backup folder is named after the entry, and kept.
    let backup = env.layout.backup(&e.id.0);
    assert_eq!(
        e.backup_dir.as_deref(),
        Some(backup.to_string_lossy().as_ref())
    );
    assert!(env.fs.objects.borrow().contains_key(&backup));
    // The staging folder is gone.
    assert!(
        !env.fs
            .objects
            .borrow()
            .keys()
            .any(|k| k.starts_with(env.layout.staging()) && k != &env.layout.staging())
    );
}

#[test]
fn a_managed_pc_blocks_installs_but_runs_rollbacks() {
    let env = Env::new();
    let mut world = World::new();
    world.policy.exclude_wu_drivers = true;
    let vendor = HelperItem::VendorInstall(VendorInstallOrder {
        candidate_id: CandidateId("v".into()),
        source_dir: SRC.into(),
        file: env.digests[0].clone(),
        devices: vec![dev(GPU)],
        source: SourceId::Dell,
        package_sha256: sha(b"p"),
    });
    let (result, _) = env.run(
        &world,
        &job(vec![HelperItem::Install(env.install()), vendor]),
    );
    assert_eq!(code(&result.outcomes[0]), Some(ErrorCode::ManagedByPolicy));
    assert_eq!(code(&result.outcomes[1]), Some(ErrorCode::ManagedByPolicy));
    assert!(world.calls().is_empty(), "nothing ran: {:?}", world.calls());
    assert!(world.dialogs.lock().expect("lock").is_empty());
}

#[test]
fn vendor_installers_stay_disabled() {
    let env = Env::new();
    let world = World::new();
    let vendor = HelperItem::VendorInstall(VendorInstallOrder {
        candidate_id: CandidateId("v".into()),
        source_dir: SRC.into(),
        file: env.digests[0].clone(),
        devices: vec![dev(GPU)],
        source: SourceId::Dell,
        package_sha256: sha(b"p"),
    });
    let (result, _) = env.run(&world, &job(vec![vendor]));
    assert_eq!(code(&result.outcomes[0]), Some(ErrorCode::NotSupported));
}

#[test]
fn cancelling_the_dialog_changes_nothing() {
    let env = Env::new();
    let mut world = World::new();
    world.confirm = Ok(false);
    let (result, _) = env.run(&world, &job(vec![HelperItem::Install(env.install())]));
    assert_eq!(result.outcomes, [ItemOutcome::Cancelled]);
    assert_eq!(world.calls(), ["verify"]);
    assert!(env.history().is_empty());
}

#[test]
fn the_plan_must_still_hold() {
    let env = Env::new();
    // The package would also take the HDMI audio device, which the plan did not show.
    let mut world = World::new();
    world.better_for = vec![GPU.into(), AUDIO.into()];
    let (result, _) = env.run(&world, &job(vec![HelperItem::Install(env.install())]));
    assert_eq!(code(&result.outcomes[0]), Some(ErrorCode::PlanChanged));
    assert!(world.dialogs.lock().expect("lock").is_empty());

    // Not better for the target any more.
    let mut world = World::new();
    world.better_for = vec![];
    let (result, _) = env.run(&world, &job(vec![HelperItem::Install(env.install())]));
    assert_eq!(code(&result.outcomes[0]), Some(ErrorCode::RankNotBetter));

    // A boot-critical device without the acknowledgement.
    let mut world = World::new();
    world.better_for = vec![GPU.into(), DISK.into()];
    let mut order = env.install();
    order.also_affected = vec![dev(DISK)];
    let (result, _) = env.run(&world, &job(vec![HelperItem::Install(order.clone())]));
    assert_eq!(code(&result.outcomes[0]), Some(ErrorCode::PlanChanged));
    // BootCritical alone is not enough: the helper also finds the restart, the other device
    // and the display risk, and each must have been acknowledged.
    order.acknowledged_risks = vec![RiskFlag::BootCritical];
    world.install_moves = vec![GPU.into(), DISK.into()];
    let (result, _) = env.run(&world, &job(vec![HelperItem::Install(order.clone())]));
    assert_eq!(code(&result.outcomes[0]), Some(ErrorCode::PlanChanged));
    order.acknowledged_risks = vec![
        RiskFlag::BootCritical,
        RiskFlag::RebootLikely,
        RiskFlag::AffectsOtherDevices,
        RiskFlag::DisplayFlicker,
    ];
    world.install_moves = vec![GPU.into(), DISK.into()];
    let (result, _) = env.run(&world, &job(vec![HelperItem::Install(order)]));
    assert!(
        matches!(&result.outcomes[0], ItemOutcome::Installed(r) if r.also_updated == [dev(DISK)])
    );
    assert_eq!(env.history().len(), 2, "one entry per changed device");

    // The staged INF is not the planned version.
    let mut world = World::new();
    world.inf.version = DriverVersion([31, 0, 15, 1]);
    let (result, _) = env.run(&world, &job(vec![HelperItem::Install(env.install())]));
    assert_eq!(code(&result.outcomes[0]), Some(ErrorCode::PlanChanged));
}

#[test]
fn a_changed_file_is_blocked_by_its_hash() {
    let env = Env::new();
    let world = World::new();
    let mut order = env.install();
    order.files[2].sha256 = sha(b"something else");
    let (result, _) = env.run(&world, &job(vec![HelperItem::Install(order)]));
    assert_eq!(code(&result.outcomes[0]), Some(ErrorCode::HashMismatch));
    assert!(world.calls().is_empty());
}

#[test]
fn restore_point_rules() {
    let env = Env::new();
    // Reused within 24 hours and the user did not agree to go on: nothing changes.
    let mut world = World::new();
    world.restore = Some(RestorePointStart {
        sequence: 7,
        reused: true,
    });
    let (result, _) = env.run(&world, &job(vec![HelperItem::Install(env.install())]));
    assert_eq!(
        code(&result.outcomes[0]),
        Some(ErrorCode::RestorePointFailed)
    );
    assert!(result.restore_point_reused);
    assert_eq!(
        world.calls(),
        ["verify", "begin Driver Manager: GPU"],
        "never END for a reused point"
    );

    // Disabled, but the user agreed: the install runs, nothing is ended.
    let mut world = World::new();
    world.restore = None;
    let mut j = job(vec![HelperItem::Install(env.install())]);
    j.proceed_without_restore_point = true;
    let (result, _) = env.run(&world, &j);
    assert!(matches!(result.outcomes[0], ItemOutcome::Installed(_)));
    assert_eq!(result.restore_point_sequence, None);
    assert!(!world.calls().iter().any(|c| c.starts_with("end")));

    // Disabled and not agreed.
    let mut world = World::new();
    world.restore = None;
    let (result, _) = env.run(&world, &job(vec![HelperItem::Install(env.install())]));
    assert_eq!(
        code(&result.outcomes[0]),
        Some(ErrorCode::RestorePointDisabled)
    );
}

#[test]
fn windows_keeping_the_old_driver_removes_the_added_package() {
    let env = Env::new();
    let mut world = World::new();
    world.install_moves = vec![];
    let (result, _) = env.run(&world, &job(vec![HelperItem::Install(env.install())]));
    assert_eq!(code(&result.outcomes[0]), Some(ErrorCode::RankNotBetter));
    assert!(world.calls().contains(&"delete oem9.inf false".to_owned()));
    assert!(
        world.calls().contains(&"end 42 false".to_owned()),
        "{:?}",
        world.calls()
    );
    assert!(env.history().is_empty());
    // The backup made for it is removed again.
    assert!(
        !env.fs
            .objects
            .borrow()
            .keys()
            .any(|k| k.starts_with(env.layout.backups()) && k != &env.layout.backups())
    );

    let world = World::new();
    *world.install_result.lock().expect("lock") = Some(InstallError::NotBetter);
    let (result, _) = env.run(&world, &job(vec![HelperItem::Install(env.install())]));
    assert_eq!(code(&result.outcomes[0]), Some(ErrorCode::RankNotBetter));
}

#[test]
fn a_failing_new_driver_is_reported_and_recorded() {
    let env = Env::new();
    let mut world = World::new();
    world.after_problem = Some(52);
    let (result, _) = env.run(&world, &job(vec![HelperItem::Install(env.install())]));
    assert_eq!(code(&result.outcomes[0]), Some(ErrorCode::InstallFailed));
    let history = env.history();
    assert_eq!(history.len(), 1);
    assert!(matches!(history[0].outcome, ItemOutcome::Failed(_)));
    assert!(world.calls().contains(&"end 42 true".to_owned()));
}

#[test]
fn rollback_uses_the_helpers_own_history() {
    let env = Env::new();
    let world = World::new();
    let (installed, _) = env.run(&world, &job(vec![HelperItem::Install(env.install())]));
    assert!(matches!(installed.outcomes[0], ItemOutcome::Installed(_)));
    let entry = env.history().remove(0);

    // The wrong device is refused.
    let wrong = RollbackOrder {
        history_id: entry.id.clone(),
        device: dev(AUDIO),
        also_affected: vec![],
        acknowledged_risks: vec![],
    };
    let (result, _) = env.run(&world, &job(vec![HelperItem::Rollback(wrong)]));
    assert_eq!(code(&result.outcomes[0]), Some(ErrorCode::InvalidInput));

    let order = RollbackOrder {
        history_id: entry.id.clone(),
        device: dev(GPU),
        also_affected: vec![],
        acknowledged_risks: vec![],
    };
    // The GPU is a display device: a rollback without that acknowledgement is refused.
    let (result, _) = env.run(&world, &job(vec![HelperItem::Rollback(order.clone())]));
    assert_eq!(code(&result.outcomes[0]), Some(ErrorCode::PlanChanged));
    let order = RollbackOrder {
        acknowledged_risks: vec![RiskFlag::DisplayFlicker],
        ..order
    };
    let (result, _) = env.run(&world, &job(vec![HelperItem::Rollback(order.clone())]));
    assert!(
        matches!(result.outcomes[0], ItemOutcome::RolledBack(_)),
        "{result:?}"
    );
    assert!(world.calls().contains(&"rollback WindowsBackup".to_owned()));
    let history = env.history();
    let rb = history.last().expect("rollback entry");
    assert_eq!(rb.action, HistoryAction::Rollback);
    assert_eq!(rb.reverts.as_ref(), Some(&entry.id));
    assert_eq!(
        rb.to.as_ref().and_then(|t| t.version),
        Some(DriverVersion([30, 0, 0, 1]))
    );

    // A second rollback of the same entry is refused.
    let (result, _) = env.run(&world, &job(vec![HelperItem::Rollback(order)]));
    assert_eq!(code(&result.outcomes[0]), Some(ErrorCode::PlanChanged));
}

#[test]
fn backups_are_deleted_without_a_restore_point() {
    let env = Env::new();
    let world = World::new();
    env.run(&world, &job(vec![HelperItem::Install(env.install())]));
    let entry = env.history().remove(0);
    let backup = env.layout.backup(&entry.id.0);
    assert!(env.fs.objects.borrow().contains_key(&backup));
    let world = World::new();
    let delete = HelperItem::DeleteBackup(DeleteBackupOrder {
        history_id: entry.id.clone(),
    });
    let (result, _) = env.run(&world, &job(vec![delete.clone()]));
    assert!(matches!(result.outcomes[0], ItemOutcome::Installed(_)));
    assert!(
        world.calls().is_empty(),
        "no restore point: {:?}",
        world.calls()
    );
    assert!(
        world.dialogs.lock().expect("lock")[0]
            .content
            .contains("geri yükleme noktası oluşturulmaz")
    );
    assert!(!env.fs.objects.borrow().contains_key(&backup));
    let last = env.history().pop().expect("entry");
    assert_eq!(last.action, HistoryAction::BackupDeleted);
    assert_eq!(last.reverts.as_ref(), Some(&entry.id));
    // Again: already deleted.
    let (result, _) = env.run(&world, &job(vec![delete]));
    assert!(matches!(result.outcomes[0], ItemOutcome::Skipped(_)));
    // Unknown entry.
    let unknown = HelperItem::DeleteBackup(DeleteBackupOrder {
        history_id: HistoryId("00000000-0000-4000-8000-ffffffffffff".into()),
    });
    let (result, _) = env.run(&world, &job(vec![unknown]));
    assert_eq!(code(&result.outcomes[0]), Some(ErrorCode::NotFound));
}

#[test]
fn an_invalid_job_is_rejected_whole() {
    let env = Env::new();
    let world = World::new();
    let mut bad = env.install();
    bad.files[0].path = r"..\x64\a.inf".into();
    let (result, _) = env.run(
        &world,
        &job(vec![
            HelperItem::Install(env.install()),
            HelperItem::Install(bad),
        ]),
    );
    assert!(
        result
            .outcomes
            .iter()
            .all(|o| code(o) == Some(ErrorCode::InvalidInput))
    );
    assert!(world.calls().is_empty());
}

#[test]
fn pure_rules() {
    let targets = [dev(GPU)];
    assert_eq!(
        flow::check_takes(&targets, &[], &[(dev(GPU), false)], &[]),
        Ok(())
    );
    assert!(
        flow::check_takes(
            &targets,
            &[dev(AUDIO)],
            &[(dev(GPU), false), (dev(AUDIO), false)],
            &[]
        )
        .is_ok()
    );
    assert!(
        flow::check_takes(
            &targets,
            &[],
            &[(dev(GPU), false), (dev(AUDIO), false)],
            &[]
        )
        .is_err()
    );
    assert!(flow::check_takes(&targets, &[], &[(dev(GPU), true)], &[]).is_err());
    assert!(
        flow::check_takes(
            &targets,
            &[],
            &[(dev(GPU), true)],
            &[RiskFlag::BootCritical]
        )
        .is_ok()
    );
    assert!(flow::check_takes(&targets, &[], &[], &[]).is_err());

    let mut f = facts("x", "Display", "oem1.inf", [1, 0, 0, 0]);
    assert!(flow::installed_key(&f).is_some());
    f.problem = Some(28);
    assert!(flow::installed_key(&f).is_none());

    let entry = |from: Option<&str>, added: bool| {
        let mut e = crate::history::tests::entry("e", HistoryAction::Install, None);
        e.published_inf = Some("oem9.inf".into());
        e.package_added_by_job = added;
        e.from = from.map(|inf| DriverSnapshot {
            inf_name: Some(inf.into()),
            provider: Some("Contoso".into()),
            version: Some(DriverVersion([1, 0, 0, 0])),
            date: DriverDate::new(2020, 1, 1),
            signature: SignatureKind::Whql,
        });
        e
    };
    let backup = Some(PathBuf::from(r"C:\b\x.inf"));
    assert_eq!(
        flow::rollback_methods(
            &entry(Some("oem3.inf"), true),
            Some("oem9.inf"),
            backup.clone()
        ),
        [
            RollbackMethod::WindowsBackup,
            RollbackMethod::ExportedPackage {
                inf_path: PathBuf::from(r"C:\b\x.inf")
            }
        ]
    );
    assert_eq!(
        flow::rollback_methods(&entry(Some("display.inf"), true), Some("oem9.inf"), None),
        [
            RollbackMethod::WindowsBackup,
            RollbackMethod::RemoveNewPackage {
                published_inf: "oem9.inf".into()
            }
        ]
    );
    assert!(
        flow::rollback_methods(&entry(Some("display.inf"), false), Some("other.inf"), None)
            .is_empty()
    );
    assert_eq!(
        flow::rollback_methods(&entry(None, true), Some("oem9.inf"), None),
        [RollbackMethod::RemoveNewPackage {
            published_inf: "oem9.inf".into()
        }]
    );

    let e = entry(Some("oem3.inf"), true);
    let mut now = facts("x", "Display", "oem3.inf", [1, 0, 0, 0]);
    now.date = DriverDate::new(2020, 1, 1);
    assert!(flow::rolled_back(&RollbackMethod::WindowsBackup, &e, &now));
    now.version = Some(DriverVersion([2, 0, 0, 0]));
    assert!(!flow::rolled_back(&RollbackMethod::WindowsBackup, &e, &now));
    let remove = RollbackMethod::RemoveNewPackage {
        published_inf: "oem9.inf".into(),
    };
    assert!(flow::rolled_back(&remove, &e, &now));
    now.inf_name = Some("OEM9.INF".into());
    assert!(!flow::rolled_back(&remove, &e, &now));
}

fn backup_dirs(env: &Env) -> Vec<PathBuf> {
    env.fs
        .objects
        .borrow()
        .keys()
        .filter(|k| k.starts_with(env.layout.backups()) && *k != &env.layout.backups())
        .cloned()
        .collect()
}

fn error_logs(events: &[JobEvent]) -> Vec<String> {
    events
        .iter()
        .filter_map(|e| match e {
            JobEvent::Log(l) if l.level == LogLevel::Error => Some(l.message.clone()),
            _ => None,
        })
        .collect()
}

fn message(outcome: &ItemOutcome) -> String {
    match outcome {
        ItemOutcome::Blocked(e) | ItemOutcome::Failed(e) => {
            format!("{} | {}", e.message, e.detail.clone().unwrap_or_default())
        }
        other => format!("{other:?}"),
    }
}

#[test]
fn an_install_whose_checks_fail_afterwards_keeps_its_backups_and_history() {
    // DiInstallDriverW succeeded, then dm-windows could not name the package: the report
    // has no name and no devices. The helper finds both itself, but reports Failed.
    let env = Env::new();
    let mut world = World::new();
    world.report_name = false;
    let (result, events) = env.run(&world, &job(vec![HelperItem::Install(env.install())]));
    assert_eq!(code(&result.outcomes[0]), Some(ErrorCode::InstallFailed));
    assert!(
        message(&result.outcomes[0]).contains("Sürücü kuruldu"),
        "{result:?}"
    );
    assert!(!error_logs(&events).is_empty());
    assert!(
        !world.calls().iter().any(|c| c.starts_with("delete")),
        "an installed package is never removed: {:?}",
        world.calls()
    );
    let history = env.history();
    assert_eq!(history.len(), 1);
    let e = &history[0];
    assert_eq!(e.device_id, dev(GPU));
    assert_eq!(e.action, HistoryAction::Install);
    assert_eq!(e.published_inf.as_deref(), Some("oem9.inf"));
    assert!(matches!(e.outcome, ItemOutcome::Failed(_)));
    let backup = env.layout.backup(&e.id.0);
    assert_eq!(
        e.backup_dir.as_deref(),
        Some(backup.to_string_lossy().as_ref())
    );
    assert!(env.fs.objects.borrow().contains_key(&backup), "backup kept");

    // The installer returned an error after Windows had moved the device.
    let env = Env::new();
    let world = World::new();
    *world.error_after_moving.lock().expect("lock") = Some(InstallError::Install(PlatformError {
        api: "SetupCopyOEMInfW",
        code: 5,
        message: "access denied".into(),
    }));
    let (result, _) = env.run(&world, &job(vec![HelperItem::Install(env.install())]));
    assert_eq!(code(&result.outcomes[0]), Some(ErrorCode::InstallFailed));
    assert!(message(&result.outcomes[0]).contains("installer reported"));
    let history = env.history();
    assert_eq!(history.len(), 1);
    assert_eq!(history[0].published_inf.as_deref(), Some("oem9.inf"));
    assert_eq!(backup_dirs(&env).len(), 1);

    // Neither the installer nor the helper can tell which devices moved: every planned
    // device gets an entry and keeps its backup.
    let env = Env::new();
    let mut world = World::new();
    world.report_name = false;
    world.read_fails_after_install = true;
    let (result, _) = env.run(&world, &job(vec![HelperItem::Install(env.install())]));
    assert_eq!(code(&result.outcomes[0]), Some(ErrorCode::InstallFailed));
    assert!(message(&result.outcomes[0]).contains("kurulmuş olabilir"));
    assert_eq!(env.history().len(), 1);
    assert_eq!(backup_dirs(&env).len(), 1);

    // The second read fails but the installer's own report is complete: installed.
    let env = Env::new();
    let mut world = World::new();
    world.read_fails_after_install = true;
    let (result, _) = env.run(&world, &job(vec![HelperItem::Install(env.install())]));
    assert!(
        matches!(&result.outcomes[0], ItemOutcome::Installed(r) if r.devices_updated == [dev(GPU)]),
        "{result:?}"
    );
}

#[test]
fn an_oracle_error_for_a_present_device_blocks_the_item() {
    let env = Env::new();
    let mut world = World::new();
    world.oracle_fails_for = vec![AUDIO.into()];
    let (result, _) = env.run(&world, &job(vec![HelperItem::Install(env.install())]));
    assert_eq!(code(&result.outcomes[0]), Some(ErrorCode::Platform));
    assert_eq!(world.calls(), ["verify"], "nothing changed");
    assert!(world.dialogs.lock().expect("lock").is_empty());

    // A device that left while it was ranked cannot be changed: it is passed over.
    let mut world = World::new();
    world.vanishes = Some(AUDIO.into());
    let (result, _) = env.run(&world, &job(vec![HelperItem::Install(env.install())]));
    assert!(
        matches!(result.outcomes[0], ItemOutcome::Installed(_)),
        "{result:?}"
    );
}

#[test]
fn the_dialog_shows_what_the_helper_found_not_what_the_job_says() {
    let env = Env::new();
    let mut world = World::new();
    world.better_for = vec![GPU.into(), AUDIO.into()];
    world.install_moves = vec![GPU.into(), AUDIO.into()];
    let mut order = env.install();
    // The app lists the disk too, and acknowledges risks the helper does not find.
    order.also_affected = vec![dev(AUDIO), dev(DISK)];
    order.acknowledged_risks = vec![
        RiskFlag::DisplayFlicker,
        RiskFlag::AffectsOtherDevices,
        RiskFlag::FragileSource,
        RiskFlag::BootCritical,
    ];
    let (result, _) = env.run(&world, &job(vec![HelperItem::Install(order.clone())]));
    assert!(
        matches!(&result.outcomes[0], ItemOutcome::Installed(r) if r.also_updated == [dev(AUDIO)]),
        "{result:?}"
    );
    let details = world.dialogs.lock().expect("lock")[0].details.clone();
    assert!(
        details
            .contains("Kur: Contoso 31.0.15.5222 (2024-03-09), Microsoft tarafından WHQL imzalı"),
        "{details}"
    );
    assert!(details.contains("GPU: yerini alacağı sürücü: Contoso 30.0.0.1 (2023-01-01)"));
    assert!(details.contains("Windows şu cihazları da bu sürücüye geçirir:"));
    assert!(details.contains("HDMI Audio: yerini alacağı sürücü"));
    assert!(
        !details.contains("Disk"),
        "the disk does not take it: {details}"
    );
    assert!(details.contains("ekran kararabilir"));
    assert!(details.contains("başka cihazlar da değişir"));
    assert!(!details.contains("kırılgan"), "{details}");
    assert!(!details.contains("başlaması için kritik"), "{details}");

    // A risk the helper finds that the user never acknowledged blocks the item.
    let mut world = World::new();
    world.signature = SignatureKind::Attestation;
    let (result, _) = env.run(&world, &job(vec![HelperItem::Install(env.install())]));
    assert_eq!(code(&result.outcomes[0]), Some(ErrorCode::PlanChanged));
    assert!(message(&result.outcomes[0]).contains("AttestationSigned"));
    assert!(world.dialogs.lock().expect("lock").is_empty());
    let mut acknowledged = env.install();
    acknowledged
        .acknowledged_risks
        .push(RiskFlag::AttestationSigned);
    let (result, _) = env.run(&world, &job(vec![HelperItem::Install(acknowledged)]));
    assert!(matches!(result.outcomes[0], ItemOutcome::Installed(_)));
    assert!(
        world.dialogs.lock().expect("lock")[0]
            .details
            .contains("attestation imzalı (WHQL testinden geçmemiş)")
    );
}

#[test]
fn not_better_removes_a_package_the_job_added() {
    let env = Env::new();
    let mut world = World::new();
    world.failure_stages = true;
    *world.install_result.lock().expect("lock") = Some(InstallError::NotBetter);
    let (result, _) = env.run(&world, &job(vec![HelperItem::Install(env.install())]));
    assert_eq!(code(&result.outcomes[0]), Some(ErrorCode::RankNotBetter));
    assert!(
        world.calls().contains(&"delete oem9.inf false".to_owned()),
        "{:?}",
        world.calls()
    );
    assert!(backup_dirs(&env).is_empty());
    assert!(env.history().is_empty());

    // Nothing in the store: nothing to remove.
    let world = World::new();
    *world.install_result.lock().expect("lock") = Some(InstallError::NotBetter);
    let (result, _) = env.run(&world, &job(vec![HelperItem::Install(env.install())]));
    assert_eq!(code(&result.outcomes[0]), Some(ErrorCode::RankNotBetter));
    assert!(!world.calls().iter().any(|c| c.starts_with("delete")));

    // A failed install that changed nothing removes it too, and reports the error.
    let mut world = World::new();
    world.failure_stages = true;
    *world.install_result.lock().expect("lock") = Some(InstallError::Install(PlatformError {
        api: "DiInstallDriverW",
        code: 2,
        message: "x".into(),
    }));
    let (result, _) = env.run(&world, &job(vec![HelperItem::Install(env.install())]));
    assert_eq!(code(&result.outcomes[0]), Some(ErrorCode::InstallFailed));
    assert!(!message(&result.outcomes[0]).contains("Sürücü kuruldu"));
    assert!(world.calls().contains(&"delete oem9.inf false".to_owned()));
    assert!(backup_dirs(&env).is_empty());
    assert!(env.history().is_empty());
}

#[test]
fn a_failed_history_write_is_reported_and_keeps_the_backups() {
    let env = Env::new();
    let world = World::new();
    // The helper never creates history.jsonl, so every append fails.
    std::fs::remove_file(env.layout.history()).expect("remove history");
    let (result, events) = env.run(&world, &job(vec![HelperItem::Install(env.install())]));
    assert_eq!(code(&result.outcomes[0]), Some(ErrorCode::HelperFailed));
    let text = message(&result.outcomes[0]);
    assert!(text.contains("Geçmiş bu değişikliği kaydedemedi"), "{text}");
    assert!(text.contains("backups kept"), "{text}");
    assert!(error_logs(&events).iter().any(|m| m.contains("yazılamadı")));
    assert_eq!(backup_dirs(&env).len(), 1, "the backup is kept");
    // The restore point still covers the change.
    assert!(world.calls().contains(&"end 42 true".to_owned()));
}

#[test]
fn a_failed_backup_removes_the_backups_made_before_it() {
    let env = Env::new();
    let world = World::new();
    world
        .devices
        .lock()
        .expect("lock")
        .get_mut(AUDIO)
        .expect("audio")
        .inf_name = Some("oem4.inf".into());
    let mut world = world;
    world.export_fails_for = Some("oem4.inf".into());
    let mut order = env.install();
    order.also_affected = vec![dev(AUDIO)];
    let (result, _) = env.run(&world, &job(vec![HelperItem::Install(order)]));
    assert_eq!(code(&result.outcomes[0]), Some(ErrorCode::InstallFailed));
    let calls = world.calls();
    assert!(calls.contains(&"export oem3.inf".to_owned()), "{calls:?}");
    assert!(calls.contains(&"export oem4.inf".to_owned()), "{calls:?}");
    assert!(!calls.contains(&"install".to_owned()));
    assert!(
        backup_dirs(&env).is_empty(),
        "the GPU's backup is gone too: {:?}",
        backup_dirs(&env)
    );
    assert!(env.history().is_empty());
}

#[test]
fn a_restore_point_that_may_still_be_pending_stops_the_job() {
    let env = Env::new();
    let mut world = World::new();
    world.restore_timeout = true;
    // Even with consent to go on without a restore point.
    let mut j = job(vec![HelperItem::Install(env.install())]);
    j.proceed_without_restore_point = true;
    let (result, events) = env.run(&world, &j);
    assert_eq!(
        code(&result.outcomes[0]),
        Some(ErrorCode::RestorePointFailed)
    );
    assert!(message(&result.outcomes[0]).contains("may still be pending"));
    assert_eq!(
        world.calls(),
        ["verify", "begin Driver Manager: GPU"],
        "no change and no END"
    );
    assert!(
        error_logs(&events)
            .iter()
            .any(|m| m.contains("may still be pending"))
    );
    assert!(env.history().is_empty());
    assert!(backup_dirs(&env).is_empty());
}

#[test]
fn rollback_from_the_backup_needs_the_recorded_version() {
    let env = Env::new();
    let world = World::new();
    let (installed, _) = env.run(&world, &job(vec![HelperItem::Install(env.install())]));
    assert!(matches!(installed.outcomes[0], ItemOutcome::Installed(_)));
    let entry = env.history().remove(0);
    // Windows' own backup does not apply: the device left the package since.
    world
        .devices
        .lock()
        .expect("lock")
        .get_mut(GPU)
        .expect("gpu")
        .inf_name = Some("oem10.inf".into());
    let order = RollbackOrder {
        history_id: entry.id.clone(),
        device: dev(GPU),
        also_affected: vec![],
        acknowledged_risks: vec![RiskFlag::DisplayFlicker],
    };

    // The backup holds another version than history recorded: it is not used.
    let mut other = World::new();
    other.backup_inf.version = DriverVersion([30, 0, 0, 2]);
    *other.devices.lock().expect("lock") = world.devices.lock().expect("lock").clone();
    let (result, _) = env.run(&other, &job(vec![HelperItem::Rollback(order.clone())]));
    assert_eq!(code(&result.outcomes[0]), Some(ErrorCode::RollbackFailed));
    assert!(!other.calls().iter().any(|c| c.starts_with("rollback")));

    // The recorded version: method 2 runs and restores it.
    let (result, _) = env.run(&world, &job(vec![HelperItem::Rollback(order)]));
    assert!(
        matches!(result.outcomes[0], ItemOutcome::RolledBack(_)),
        "{result:?}"
    );
    assert!(
        world
            .calls()
            .iter()
            .any(|c| c.starts_with("rollback ExportedPackage")),
        "{:?}",
        world.calls()
    );
}

#[test]
fn the_helpers_own_rules() {
    let gpu = facts("GPU", "Display", "oem3.inf", [30, 0, 0, 1]);
    let nic = facts("NIC", "Net", "oem5.inf", [31, 0, 0, 0]);
    let disk = facts("Disk", "DiskDrive", "disk.inf", [10, 0, 0, 1]);
    assert_eq!(
        flow::found_risks(&[&gpu], false, Some(SignatureKind::Whql)),
        [RiskFlag::DisplayFlicker]
    );
    assert_eq!(
        flow::found_risks(&[&nic, &disk], true, Some(SignatureKind::Attestation)),
        [
            RiskFlag::BootCritical,
            RiskFlag::RebootLikely,
            RiskFlag::AffectsOtherDevices,
            RiskFlag::NetworkDrop,
            RiskFlag::AttestationSigned
        ]
    );
    assert!(flow::check_acknowledged(&[RiskFlag::DisplayFlicker], &[]).is_err());
    assert!(
        flow::check_acknowledged(
            &[RiskFlag::DisplayFlicker],
            &[RiskFlag::DisplayFlicker, RiskFlag::FragileSource]
        )
        .is_ok()
    );

    let v = |x| DriverVersion([30, 0, 0, x]);
    assert_eq!(flow::compare(&gpu, v(2)), Compared::Newer);
    assert_eq!(flow::compare(&gpu, v(1)), Compared::SameVersion);
    assert_eq!(flow::compare(&gpu, v(0)), Compared::OlderVersion);
    let mut none = gpu.clone();
    none.problem = Some(28);
    assert_eq!(flow::compare(&none, v(2)), Compared::NoDriver);
    none.problem = None;
    none.version = None;
    assert_eq!(flow::compare(&none, v(2)), Compared::Unknown);

    // The summary lists the devices the helper's ranking found, never the job's lists.
    let inf = InfFacts {
        provider: Some("Contoso".into()),
        version: v(2),
        date: DriverDate::new(2024, 3, 9).expect("date"),
    };
    let summary = flow::install_summary(
        &[dev(GPU)],
        &[(dev(GPU), gpu.clone()), (dev(AUDIO), nic.clone())],
        &inf,
        SignatureKind::Whql,
        vec![RiskFlag::AffectsOtherDevices],
    );
    match summary {
        ItemSummary::Install {
            devices,
            also_affected,
            risks,
            signature,
            ..
        } => {
            assert_eq!(devices.len(), 1);
            assert_eq!(devices[0].name, "GPU");
            assert_eq!(devices[0].current, "Contoso 30.0.0.1 (2023-01-01)");
            assert_eq!(devices[0].compared, Compared::Newer);
            assert_eq!(also_affected.len(), 1);
            assert_eq!(also_affected[0].name, "NIC");
            assert_eq!(also_affected[0].compared, Compared::OlderVersion);
            assert_eq!(risks, [RiskFlag::AffectsOtherDevices]);
            assert_eq!(signature, SignatureKind::Whql);
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn what_an_install_moved_comes_from_the_helpers_reads_too() {
    let snap = |items: &[(&str, Option<&str>)]| -> Vec<(DeviceId, Option<String>)> {
        items
            .iter()
            .map(|(id, inf)| (dev(id), inf.map(Into::into)))
            .collect()
    };
    let before = snap(&[
        ("A", Some("oem1.inf")),
        ("B", Some("oem9.inf")),
        ("C", None),
    ]);
    let after = snap(&[
        ("A", Some("oem9.inf")),
        ("B", Some("oem9.inf")),
        ("C", None),
    ]);
    assert_eq!(
        flow::moved_between(&before, &after, Some("OEM9.INF")),
        [dev("A")]
    );
    assert_eq!(flow::moved_between(&before, &after, None), [dev("A")]);
    assert_eq!(
        flow::common_inf(&after, &[dev("A")]).as_deref(),
        Some("oem9.inf")
    );
    let split = snap(&[("A", Some("oem9.inf")), ("B", Some("oem8.inf"))]);
    assert_eq!(flow::common_inf(&split, &[dev("A"), dev("B")]), None);

    let report = |published: Option<&str>, moved: Vec<DeviceId>| {
        Ok(InstallReport {
            published_inf: published.map(Into::into),
            devices_updated: moved,
            also_updated: vec![],
            reboot_required: false,
        })
    };
    // All known.
    let f = flow::install_facts(
        &report(Some("oem9.inf"), vec![dev("A")]),
        &before,
        &Ok(after.clone()),
        || unreachable!("named by the installer"),
    );
    assert_eq!(
        (f.published.as_deref(), f.moved, f.unknown, f.problems.len()),
        (Some("oem9.inf"), vec![dev("A")], false, 0)
    );
    // No name and no devices in the report: the helper's read finds both.
    let f = flow::install_facts(&report(None, vec![]), &before, &Ok(after.clone()), || None);
    assert_eq!(f.published.as_deref(), Some("oem9.inf"));
    assert_eq!(f.moved, [dev("A")]);
    assert_eq!(f.problems.len(), 1, "still reported: {:?}", f.problems);
    // Nothing known at all.
    let f = flow::install_facts(&report(None, vec![]), &before, &Err("x".into()), || None);
    assert!(f.unknown);
    // NotBetter: Windows changed nothing, even when the devices cannot be read.
    let f = flow::install_facts(
        &Err(InstallError::NotBetter),
        &before,
        &Err("x".into()),
        || Some("oem9.inf".into()),
    );
    assert!(!f.unknown && f.moved.is_empty() && f.problems.is_empty());
    assert_eq!(f.published.as_deref(), Some("oem9.inf"));

    // A change History could not record becomes Failed, and says what was kept.
    let o = flow::not_recorded(
        ItemOutcome::Installed(InstallReport {
            published_inf: None,
            devices_updated: vec![],
            also_updated: vec![],
            reboot_required: false,
        }),
        "Sürücü kuruldu",
        "disk full",
        &[r"C:\b\1".into()],
    );
    assert_eq!(code(&o), Some(ErrorCode::HelperFailed));
    assert!(message(&o).contains("disk full") && message(&o).contains(r"C:\b\1"));
}

#[test]
fn an_english_job_gets_an_english_dialog() {
    let env = Env::new();
    let mut world = World::new();
    world.better_for = vec![GPU.into()];
    let mut english = job(vec![HelperItem::Install(env.install())]);
    english.language = dm_core::lang::Language::En;
    let (result, _) = env.run(&world, &english);
    assert!(
        matches!(&result.outcomes[0], ItemOutcome::Installed(_)),
        "{result:?}"
    );
    let dialog = world.dialogs.lock().expect("lock")[0].clone();
    assert!(
        dialog
            .instruction
            .starts_with("Make these changes on this PC?"),
        "{dialog:?}"
    );
    assert!(
        dialog
            .details
            .contains("Install: Contoso 31.0.15.5222 (2024-03-09), WHQL signed by Microsoft"),
        "{dialog:?}"
    );
    assert_eq!(dialog.confirm_label, "Change drivers");
    // The test thread stays Turkish afterwards.
    assert_eq!(dm_core::lang::current(), dm_core::lang::Language::Tr);
}
