//! `RankingOracle` for Windows: how Windows itself would rank one INF for one device,
//! without installing anything (ARCHITECTURE.md 10.3). Unprivileged and read-only; runs on
//! the SetupAPI thread; never calls a class installer.

use std::path::Path;

use dm_core::{
    error::PlatformError,
    ids::DeviceId,
    platform::{OracleMatch, RankingOracle},
};
use windows::Win32::Devices::DeviceAndDriverInstallation::{
    DI_ENUMSINGLEINF, DI_FLAGSEX_ALLOWEXCLUDEDDRVS,
};

use crate::{
    drvlist::{self, DeviceIds, DeviceSet, ERROR_FILENAME_EXCED_RANGE, RawNode},
    setupapi_thread,
    wide::path_to_wide,
};

/// `SP_DEVINSTALL_PARAMS_W.DriverPath` is `WCHAR[MAX_PATH]`: 259 characters and the NUL.
pub(crate) const MAX_DRIVER_PATH: usize = 259;

/// `ERROR_INVALID_PARAMETER`.
const ERROR_INVALID_PARAMETER: u32 = 87;
/// `ERROR_NO_SUCH_DEVINST`.
const ERROR_NO_SUCH_DEVINST: u32 = 0xE000_020B;

const API: &str = "RankingOracle::rank";

/// The Windows ranking oracle.
#[derive(Debug, Default, Clone, Copy)]
pub struct WindowsRankingOracle;

impl WindowsRankingOracle {
    pub fn new() -> Self {
        Self
    }
}

/// Refuses an INF path the oracle cannot pass to SetupAPI: not absolute, not an `.inf`, or
/// longer than `DriverPath` holds. Returns the path as UTF-16 without its NUL.
pub(crate) fn check_inf_path(inf_path: &Path) -> Result<Vec<u16>, PlatformError> {
    let mut wide = path_to_wide(inf_path);
    wide.pop(); // the NUL
    if wide.len() > MAX_DRIVER_PATH {
        return Err(PlatformError {
            api: API,
            code: ERROR_FILENAME_EXCED_RANGE,
            message: format!(
                "INF path has {} characters; at most {MAX_DRIVER_PATH} fit",
                wide.len()
            ),
        });
    }
    let is_inf = inf_path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("inf"));
    if !inf_path.is_absolute() || !is_inf || wide.contains(&0) {
        return Err(PlatformError {
            api: API,
            code: ERROR_INVALID_PARAMETER,
            message: "not an absolute path to an .inf file".into(),
        });
    }
    Ok(wide)
}

impl RankingOracle for WindowsRankingOracle {
    fn rank(
        &self,
        device: &DeviceId,
        inf_path: &Path,
    ) -> Result<Option<OracleMatch>, PlatformError> {
        // Longer paths are rejected first, before any SetupAPI call.
        let path = check_inf_path(inf_path)?;
        let id = device.0.clone();
        let (ids, nodes) = setupapi_thread::run(API, move || rank_nodes(&id, &path))??;
        let best = nodes.into_iter().next();
        let result = best.map(|node| oracle_match(node, &ids));
        tracing::info!(
            device_id = %device.redacted(),
            inf = %inf_path.display(),
            rank = result.as_ref().map(|m| format!("{:#010x}", m.rank.0)),
            "oracle ranked an INF"
        );
        Ok(result)
    }
}

/// On the SetupAPI thread: every node `inf` offers the device, best first.
fn rank_nodes(instance_id: &str, inf: &[u16]) -> Result<(DeviceIds, Vec<RawNode>), PlatformError> {
    let ids = DeviceIds::read(instance_id)?.ok_or_else(|| PlatformError {
        api: "CM_Locate_DevNodeW",
        code: ERROR_NO_SUCH_DEVINST,
        message: "the device is not on this PC".into(),
    })?;
    let set = DeviceSet::open(instance_id, None)?;
    set.set_install_params(DI_ENUMSINGLEINF, DI_FLAGSEX_ALLOWEXCLUDEDDRVS, Some(inf))?;
    set.build_compatible_list()?;
    let mut nodes = set.nodes()?;
    drvlist::sort_best_first(&mut nodes);
    Ok((ids, nodes))
}

fn oracle_match(node: RawNode, ids: &DeviceIds) -> OracleMatch {
    // The device's own ID by the rank; the INF entry's ID when the match type is not
    // defined.
    let matched_id = ids
        .matched_id(node.rank)
        .or(node.inf_hardware_id)
        .unwrap_or_default();
    OracleMatch {
        rank: node.rank,
        matched_id,
        version: node.version,
        date: node.date,
        provider: node.provider,
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    #[test]
    fn long_paths_are_refused_before_anything_else() {
        let fits = PathBuf::from(format!(r"C:\{}.inf", "a".repeat(MAX_DRIVER_PATH - 7)));
        assert_eq!(check_inf_path(&fits).expect("fits").len(), MAX_DRIVER_PATH);
        let long = PathBuf::from(format!(r"C:\{}.inf", "a".repeat(MAX_DRIVER_PATH - 6)));
        assert_eq!(
            check_inf_path(&long).unwrap_err().code,
            ERROR_FILENAME_EXCED_RANGE
        );
        // Length wins even for a path that is wrong in other ways.
        let long_relative = PathBuf::from("a".repeat(400));
        assert_eq!(
            check_inf_path(&long_relative).unwrap_err().code,
            ERROR_FILENAME_EXCED_RANGE
        );
    }

    #[test]
    fn only_absolute_inf_paths_are_ranked() {
        for bad in [r"x.inf", r"..\x.inf", r"C:\x.sys", r"C:\dir\"] {
            assert_eq!(
                check_inf_path(Path::new(bad)).unwrap_err().code,
                ERROR_INVALID_PARAMETER,
                "{bad}"
            );
        }
        assert!(check_inf_path(Path::new(r"C:\Windows\INF\machine.INF")).is_ok());
    }
}
