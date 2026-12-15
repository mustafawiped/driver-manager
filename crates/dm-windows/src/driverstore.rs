//! `DriverStoreSearch` for Windows: a device's compatible-driver list from the published
//! and in-box INFs, ranked by Windows itself (D24, ARCHITECTURE.md 9.12). Unprivileged and
//! read-only; never installs, never calls a class installer.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Mutex, PoisonError},
    time::{Instant, SystemTime},
};

use dm_core::{
    error::PlatformError,
    ids::DeviceId,
    platform::{Budget, DriverStoreSearch, StoreDriver},
    signature::{SignatureInfo, SignatureKind},
};
use windows::{
    Win32::Devices::DeviceAndDriverInstallation::{
        DI_FLAGSEX_ALLOWEXCLUDEDDRVS, DI_FLAGSEX_SEARCH_PUBLISHED_INFS,
        SETUP_DI_DEVICE_INSTALL_FLAGS, SetupGetInfDriverStoreLocationW,
    },
    core::PCWSTR,
};

use crate::{
    drvlist::{self, DeviceIds, DeviceSet, RawNode},
    inventory,
    setupapi_thread::{self, CancelSlot},
    wide::{from_wide, path_to_wide},
};

/// `ERROR_NO_SUCH_DEVINST`: the device is not on this PC.
const ERROR_NO_SUCH_DEVINST: u32 = 0xE000_020B;

/// The Windows Driver Store source. Keeps INF signatures across calls, keyed by INF path
/// and file time; verdicts that could not be determined are not kept.
#[derive(Debug, Default)]
pub struct WindowsDriverStore {
    signatures: Mutex<HashMap<PathBuf, (Option<SystemTime>, SignatureInfo)>>,
}

impl WindowsDriverStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// The INF's signature, from the cache or checked now (35 to 50 ms per INF).
    fn signature(&self, inf: &Path) -> SignatureInfo {
        let key = PathBuf::from(inf.as_os_str().to_ascii_lowercase());
        let modified = std::fs::metadata(inf).and_then(|m| m.modified()).ok();
        if let Some((when, info)) = self
            .signatures
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&key)
            && *when == modified
        {
            return info.clone();
        }
        let info = inventory::signature_of(inf);
        if info.kind != SignatureKind::Unknown {
            self.signatures
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .insert(key, (modified, info.clone()));
        }
        info
    }
}

impl DriverStoreSearch for WindowsDriverStore {
    fn compatible_drivers(
        &self,
        device: &DeviceId,
        budget: &Budget,
    ) -> Result<Vec<StoreDriver>, PlatformError> {
        const API: &str = "SetupDiBuildDriverInfoList";
        if let Some(reason) = budget.stop_reason(Instant::now()) {
            return Err(PlatformError::stopped(API, reason));
        }
        let started = Instant::now();
        let slot = CancelSlot::new();
        let id = device.0.clone();
        let job_slot = std::sync::Arc::clone(&slot);
        let (ids, nodes) =
            setupapi_thread::run_watched(API, budget, slot, move || list(&id, job_slot))?;
        let listed_ms = started.elapsed().as_millis() as u64;

        let mut drivers = Vec::with_capacity(nodes.len());
        let mut unsigned_checks = 0usize;
        for node in nodes {
            // Signatures are checked on this thread, not the SetupAPI one. When the budget
            // runs out the list is kept and the remaining signatures stay unknown (`None`).
            let signature = if budget.stop_reason(Instant::now()).is_none() {
                Some(self.signature(&node.inf_path))
            } else {
                unsigned_checks += 1;
                None
            };
            let package_inf = store_location(&node.inf_path);
            drivers.push(store_driver(node, &ids, signature, package_inf));
        }
        tracing::info!(
            device_id = %device.redacted(),
            drivers = drivers.len(),
            installed = drivers.iter().any(|d| d.installed),
            signatures_skipped = unsigned_checks,
            listed_ms,
            elapsed_ms = started.elapsed().as_millis() as u64,
            "Driver Store list built"
        );
        Ok(drivers)
    }
}

/// On the SetupAPI thread: the device's IDs and its compatible-driver list, best first.
fn list(
    instance_id: &str,
    slot: std::sync::Arc<CancelSlot>,
) -> Result<(DeviceIds, Vec<RawNode>), PlatformError> {
    let ids = DeviceIds::read(instance_id)?.ok_or_else(|| PlatformError {
        api: "CM_Locate_DevNodeW",
        code: ERROR_NO_SUCH_DEVINST,
        message: "the device is not on this PC".into(),
    })?;
    let set = DeviceSet::open(instance_id, Some(slot))?;
    // Published (oem<N>.inf) and in-box INFs. `DI_FLAGSEX_ALLOWEXCLUDEDDRVS` keeps
    // `ExcludeFromSelect` nodes (most in-box drivers, including installed ones) and bad
    // nodes in the list, so the installed node is never missing and bad ones are marked.
    set.set_install_params(
        SETUP_DI_DEVICE_INSTALL_FLAGS(0),
        DI_FLAGSEX_SEARCH_PUBLISHED_INFS | DI_FLAGSEX_ALLOWEXCLUDEDDRVS,
        None,
    )?;
    set.build_compatible_list()?;
    let mut nodes = set.nodes()?;
    drvlist::sort_best_first(&mut nodes);
    Ok((ids, nodes))
}

/// The INF's copy in the driver store, whose folder holds the whole package
/// (`SetupGetInfDriverStoreLocationW`). Read-only. `None` when Windows does not know it.
fn store_location(inf: &Path) -> Option<PathBuf> {
    let name = path_to_wide(inf);
    let mut buffer = vec![0u16; 1024];
    let mut required = 0u32;
    // SAFETY: `name` is NUL-terminated and outlives the call; the buffer length is passed
    // with the slice and `required` is a valid out pointer.
    let first = unsafe {
        SetupGetInfDriverStoreLocationW(
            PCWSTR(name.as_ptr()),
            None,
            PCWSTR::null(),
            &mut buffer,
            Some(&mut required),
        )
    };
    if let Err(e) = first {
        if required as usize <= buffer.len() || required > 32_768 {
            tracing::debug!(error = %e, "driver store location unknown");
            return None;
        }
        buffer = vec![0u16; required as usize];
        // SAFETY: as above, with a buffer of the size Windows asked for.
        unsafe {
            SetupGetInfDriverStoreLocationW(
                PCWSTR(name.as_ptr()),
                None,
                PCWSTR::null(),
                &mut buffer,
                Some(&mut required),
            )
        }
        .ok()?;
    }
    let path = from_wide(&buffer);
    (!path.is_empty()).then(|| PathBuf::from(path))
}

fn store_driver(
    node: RawNode,
    ids: &DeviceIds,
    signature: Option<SignatureInfo>,
    package_inf: Option<PathBuf>,
) -> StoreDriver {
    StoreDriver {
        installed: node.is_installed(ids),
        excluded: node.excluded(),
        matched_id: ids.matched_id(node.rank),
        inf_path: node.inf_path,
        package_inf,
        inf_section: node.inf_section,
        description: node.description,
        provider: node.provider,
        manufacturer: node.manufacturer,
        version: node.version,
        date: node.date,
        rank: node.rank,
        signature,
    }
}

#[cfg(test)]
mod tests {
    use std::{sync::Arc, time::Duration};

    use super::*;
    use crate::cfgmgr;

    /// ARCHITECTURE.md 3, D24: `SetupDiCancelDriverInfoSearch` from another thread stops a
    /// compatible-driver search that is running. Builds each present device's list (on the
    /// SetupAPI thread) while a second thread cancels it after a short delay, and counts how
    /// the builds end. Read-only.
    #[test]
    #[ignore = "reads the live Driver Store; run with --include-ignored"]
    fn cancel_interrupts_a_running_search() {
        let ids = cfgmgr::device_ids(false).expect("device IDs");
        let mut outcomes: HashMap<String, usize> = HashMap::new();
        for id in ids
            .iter()
            .filter(|id| !id.eq_ignore_ascii_case(r"HTREE\ROOT\0"))
        {
            let slot = CancelSlot::new();
            let canceller = {
                let slot = Arc::clone(&slot);
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_micros(500));
                    slot.cancel();
                })
            };
            let id = id.clone();
            let job_slot = Arc::clone(&slot);
            let outcome = setupapi_thread::run("test", move || {
                let set = DeviceSet::open(&id, Some(job_slot))?;
                set.set_install_params(
                    SETUP_DI_DEVICE_INSTALL_FLAGS(0),
                    DI_FLAGSEX_SEARCH_PUBLISHED_INFS | DI_FLAGSEX_ALLOWEXCLUDEDDRVS,
                    None,
                )?;
                // Straight to SetupAPI, without the slot's own pre-check, so that only the
                // cross-thread cancel can stop it.
                let mut data = set.data_for_test();
                // SAFETY: `set` is open on this thread and `data` names its device.
                let built = unsafe {
                    windows::Win32::Devices::DeviceAndDriverInstallation::SetupDiBuildDriverInfoList(
                        set.handle_for_test(),
                        Some(&mut data),
                        windows::Win32::Devices::DeviceAndDriverInstallation::SPDIT_COMPATDRIVER,
                    )
                };
                Ok::<_, PlatformError>(built.map_err(|e| drvlist::win32_code(&e)))
            })
            .expect("job")
            .expect("open");
            canceller.join().expect("canceller");
            let key = match outcome {
                Ok(()) => "built".to_owned(),
                Err(code) => format!("failed {code:#x}"),
            };
            *outcomes.entry(key).or_default() += 1;
        }
        eprintln!("builds under a 0.5 ms cancel: {outcomes:?}");
        assert!(
            outcomes.contains_key(&format!("failed {:#x}", PlatformError::CANCELLED)),
            "no build ended with ERROR_CANCELLED: {outcomes:?}"
        );
    }
}
