//! The composition root (ARCHITECTURE.md section 5): builds the platform implementations
//! of the `dm-core` traits, hands them to `dm-pipeline` through the commands, and runs
//! the Tauri app.

mod assistant;
mod commands;
mod logging;
mod state;
mod update;

use std::{path::PathBuf, sync::Arc};

use dm_core::{
    error::AppError,
    platform::{HardwareInventory, PackageVerifier},
};
use dm_pipeline::{
    fetch::NetDownloader,
    jobs::{JobDeps, JobPaths, Jobs},
};
use dm_sources::{PlatformServices, RegistryConfig, SourceRegistry};
use tauri::{Manager, RunEvent};

use crate::state::AppState;

#[cfg(windows)]
fn hardware_inventory() -> Arc<dyn HardwareInventory> {
    Arc::new(dm_windows::WindowsInventory::new())
}

#[cfg(windows)]
fn platform_services() -> PlatformServices {
    PlatformServices {
        windows_update: Arc::new(dm_windows::WindowsUpdateSearcher::new()),
        driver_store: Arc::new(dm_windows::WindowsDriverStore::new()),
    }
}

/// `%ProgramData%\DriverManager`, the helper's folder: the app only reads `history.jsonl`
/// and `logs\helper` there (ARCHITECTURE.md 18).
#[cfg(windows)]
fn helper_data_dir() -> Option<PathBuf> {
    match dm_windows::known::known_folder(dm_windows::known::KnownFolder::ProgramData) {
        Ok(dir) => Some(dir.join("DriverManager")),
        Err(e) => {
            tracing::warn!(error = %e, "ProgramData not found: history and helper logs are unavailable");
            None
        }
    }
}

/// The helper ships next to the app (`bundle.externalBin`; the MSI puts both in
/// `%ProgramFiles%\Driver Manager`). Release builds refuse to launch it from anywhere else
/// (D10, `WindowsHelperLauncher`).
fn helper_path() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join("dm-helper.exe")))
        .unwrap_or_else(|| PathBuf::from("dm-helper.exe"))
}

/// The job runner: the Windows implementations of the Phase 4 traits, the download
/// clients and the folders it works in.
#[cfg(windows)]
fn jobs(
    data_dir: Option<&std::path::Path>,
    verifier: Arc<dyn PackageVerifier>,
) -> Result<Jobs, AppError> {
    let helper_dir = helper_data_dir();
    let mut log_dirs: Vec<PathBuf> = logging::default_dir().into_iter().collect();
    log_dirs.extend(helper_dir.as_ref().map(|d| d.join("logs").join("helper")));
    let paths = JobPaths {
        // Without a data folder, downloads go to the temporary folder; they are deleted
        // after the job either way.
        work_dir: data_dir.map_or_else(
            || std::env::temp_dir().join("DriverManager").join("work"),
            |d| d.join("work"),
        ),
        history_file: helper_dir
            .unwrap_or_else(|| PathBuf::from(r"C:\ProgramData\DriverManager"))
            .join("history.jsonl"),
        log_dirs,
    };
    let deps = JobDeps {
        verifier,
        oracle: Arc::new(dm_windows::WindowsRankingOracle::new()),
        restore_points: Arc::new(dm_windows::WindowsRestorePoints::new()),
        launcher: Arc::new(dm_windows::WindowsHelperLauncher::new(helper_path())),
        disk: Arc::new(dm_windows::WindowsDiskSpace::new()),
        downloader: Arc::new(NetDownloader::new(
            dm_sources::allowlist(),
            dm_net::NetConfig::default(),
        )?),
        store: Arc::new(dm_windows::WindowsDriverStore::new()),
    };
    Ok(Jobs::new(deps, paths))
}

/// Builds the backend state: settings and freshness records from the data folder, every
/// source of this build (the Catalog concurrency comes from the saved settings), and the
/// job runner. Leftover work folders older than 7 days are removed in the background.
fn app_state() -> Result<AppState, Box<dyn std::error::Error>> {
    let data_dir = state::default_data_dir();
    let saved = data_dir
        .as_deref()
        .map(|d| dm_pipeline::settings::load_settings(&dm_pipeline::settings::settings_path(d)))
        .unwrap_or_default();
    let sources = SourceRegistry::new(
        platform_services(),
        RegistryConfig {
            data_dir: data_dir.clone(),
            catalog_concurrency: saved.catalog_concurrency,
            // The details gate's language check needs this Windows' Catalog language
            // names; it stays off (ARCHITECTURE.md 24).
            languages: None,
        },
    )?;
    let verifier: Arc<dyn PackageVerifier> = Arc::new(dm_windows::WindowsPackageVerifier::new());
    // Dell and HP check their catalog CABs' Authenticode signer with it (fail closed
    // without one).
    sources.set_package_verifier(Arc::clone(&verifier));
    let jobs = jobs(data_dir.as_deref(), verifier)?;
    // The assistant reaches only the allow-list's `assistant` row (api.anthropic.com).
    let assistant = dm_assistant::Assistant::new(Arc::new(dm_assistant::NetTransport::new(
        dm_sources::allowlist(),
    )?));
    let state = AppState::new(
        hardware_inventory(),
        sources,
        jobs,
        data_dir,
        assistant,
        Arc::new(dm_windows::WindowsSecretStore::new()),
    );
    state.apply_language();
    let runner = Arc::clone(&state.jobs);
    std::thread::spawn(move || {
        let removed = runner.remove_old_work();
        if removed > 0 {
            tracing::info!(removed, "old work folders removed");
        }
    });
    Ok(state)
}

#[cfg(not(windows))]
compile_error!(
    "Driver Manager v1 runs on Windows only; another platform adds its HardwareInventory here."
);

pub fn run() {
    // Logging starts before the app is built, so a failure to create the window or the
    // WebView (in `build`, or in `setup`, which Tauri turns into a panic) reaches the log.
    logging::start(logging::default_dir().as_deref());
    // No paths here: they contain the Windows account name.
    tracing::info!(
        version = env!("CARGO_PKG_VERSION"),
        "Driver Manager started"
    );

    let built = tauri::Builder::default()
        // Its JavaScript API is not granted: the app calls `check_update` and
        // `install_update` (update.rs).
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            app.manage(app_state()?);
            app.manage(update::PendingUpdate::default());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_system_info,
            commands::scan_devices,
            commands::get_device_detail,
            commands::list_sources,
            commands::search_updates,
            commands::cancel_search,
            commands::plan_install,
            commands::plan_rollback,
            commands::plan_delete_backup,
            commands::plan_remove,
            commands::plan_reinstall,
            commands::execute_plan,
            commands::cancel_job,
            commands::list_history,
            commands::list_log,
            commands::get_restore_status,
            commands::get_settings,
            commands::set_settings,
            commands::get_language,
            commands::get_allowlist,
            commands::open_link,
            commands::open_logs_folder,
            update::check_update,
            update::install_update,
            assistant::get_assistant_status,
            assistant::set_assistant_key,
            assistant::clear_assistant_key,
            assistant::assistant_send,
            assistant::assistant_cancel,
            assistant::assistant_reset,
        ])
        .build(tauri::generate_context!());
    let app = match built {
        Ok(app) => app,
        Err(e) => {
            tracing::error!(error = %e, "the app could not start");
            logging::close();
            std::process::exit(1);
        }
    };

    app.run(|_handle, event| {
        if let RunEvent::Exit = event {
            tracing::info!("Driver Manager exiting");
            logging::close();
        }
    });
}
