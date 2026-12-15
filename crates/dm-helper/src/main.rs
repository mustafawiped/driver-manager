//! dm-helper.exe (ARCHITECTURE.md 4.2, 4.3, 12): hardening first, then the location
//! check, the data folder, the log, and one of the two modes. Exit codes: `dm_helper::exit`.
#![cfg_attr(windows, windows_subsystem = "windows")]
#![forbid(unsafe_code)]

#[cfg(not(windows))]
fn main() {
    eprintln!("dm-helper runs on Windows only");
    std::process::exit(2);
}

#[cfg(windows)]
fn main() {
    std::process::exit(app::main());
}

#[cfg(windows)]
mod app {
    use std::sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    };

    use dm_core::helper_proto::FromHelper;
    use dm_helper::{
        args::{self, Mode, RunArgs},
        datadir::{self, Layout},
        exit, flow, logging, session,
        session::AppLink,
        windows::{PipeLink, WindowsDataFs, WindowsSourceFiles, WindowsSystem},
    };
    use dm_windows::{
        WindowsDriverInstaller, WindowsDriverStore, WindowsPackageVerifier, WindowsRankingOracle,
        WindowsRestorePoints, hardening, known, restore, token::ParentProcess,
    };

    /// Development only, debug builds only: `DM_UNSAFE_DEV_HELPER=1` skips the install
    /// location and parent image checks, so the helper can run from `target\debug`.
    fn unsafe_dev_run() -> bool {
        cfg!(debug_assertions) && std::env::var_os("DM_UNSAFE_DEV_HELPER").is_some_and(|v| v == "1")
    }

    pub fn main() -> i32 {
        // 4.3: before anything else.
        let hardening = match hardening::harden_process() {
            Ok(h) => h,
            Err(e) => {
                eprintln!("dm-helper: hardening failed: {e}");
                return exit::UNSAFE_LOCATION;
            }
        };
        let dev = unsafe_dev_run();
        let exe = match std::env::current_exe() {
            Ok(p) => p,
            Err(e) => {
                eprintln!("dm-helper: cannot read its own path: {e}");
                return exit::UNSAFE_LOCATION;
            }
        };
        if !dev && let Err(e) = hardening::check_install_location(&exe) {
            eprintln!("dm-helper: refusing to run from an unsafe location: {e}");
            return exit::UNSAFE_LOCATION;
        }
        let argv: Vec<String> = std::env::args().skip(1).collect();
        let mode = match args::parse(&argv) {
            Ok(m) => m,
            Err(e) => {
                eprintln!("dm-helper: {e}");
                return exit::BAD_ARGUMENTS;
            }
        };
        let layout = match known::known_folder(known::KnownFolder::ProgramData) {
            Ok(p) => Layout::under(&p),
            Err(e) => {
                eprintln!("dm-helper: cannot find ProgramData: {e}");
                return exit::DATA_DIR;
            }
        };
        let fs = WindowsDataFs;
        let data = match mode {
            Mode::PrepareDataDir => {
                datadir::prepare(&fs, &layout).map(|a| format!("prepared: {a:?}"))
            }
            Mode::Run(_) => datadir::ensure_for_job(&fs, &layout).map(|()| "checked".to_owned()),
        };
        let log_dir = data.is_ok().then(|| layout.helper_logs());
        if let Err(e) = logging::init(log_dir.as_deref()) {
            eprintln!("dm-helper: logging failed: {e}");
        }
        tracing::info!(
            pid = std::process::id(),
            exe = %exe.display(),
            redirection_trust = hardening.redirection_trust,
            image_load_policy = hardening.image_load_policy,
            dev,
            "helper started"
        );
        match data {
            Ok(what) => tracing::info!(folder = %layout.root.display(), "data folder {what}"),
            Err(e) => {
                tracing::error!(folder = %layout.root.display(), error = %e, "data folder unusable");
                return exit::DATA_DIR;
            }
        }
        match mode {
            Mode::PrepareDataDir => exit::OK,
            Mode::Run(run) => run_job(&run, &layout, dev),
        }
    }

    fn run_job(run: &RunArgs, layout: &Layout, dev: bool) -> i32 {
        let parent = match ParentProcess::open(run.parent_pid) {
            Ok(p) => p,
            Err(e) => {
                tracing::error!(error = %e, "cannot open the parent process");
                return exit::PIPE;
            }
        };
        let pipe = match dm_helper::windows::connect(&run.pipe, &parent, !dev) {
            Ok(p) => p,
            Err(e) => {
                tracing::error!(error = %e, "pipe refused");
                return exit::PIPE;
            }
        };
        let link: Arc<dyn AppLink> = Arc::new(PipeLink(pipe));
        let job = match session::handshake(link.as_ref(), &run.nonce, std::process::id()) {
            Ok(j) => j,
            Err(e) => {
                tracing::error!(error = %e, "handshake failed");
                return exit::PIPE;
            }
        };
        // Every text the helper writes, on any thread, in the app's language.
        dm_core::lang::set_global(job.language);
        // 12.2: COM security before the restore point and WMI calls.
        let _com = match restore::initialize_com_security() {
            Ok(c) => Some(c),
            Err(e) => {
                tracing::warn!(error = %e, "COM security could not be initialized; restore points may fail");
                None
            }
        };
        let system = match WindowsSystem::new(&parent) {
            Ok(s) => s,
            Err(e) => {
                tracing::error!(error = %e, "cannot find the Windows folder");
                return exit::INTERNAL;
            }
        };
        let files = WindowsSourceFiles::new(&parent);
        let verifier = WindowsPackageVerifier::new();
        let oracle = WindowsRankingOracle::new();
        let store = WindowsDriverStore::new();
        let restore_points = WindowsRestorePoints::new();
        let installer = WindowsDriverInstaller::new();
        let fs = WindowsDataFs;
        let deps = flow::Deps {
            system: &system,
            verifier: &verifier,
            oracle: &oracle,
            store: &store,
            restore: &restore_points,
            installer: &installer,
            files: &files,
            fs: &fs,
            layout,
        };
        let cancel = Arc::new(AtomicBool::new(false));
        let done = Arc::new(AtomicBool::new(false));
        let watcher =
            session::watch_cancel(Arc::clone(&link), Arc::clone(&cancel), Arc::clone(&done));
        let mut send_failed = false;
        let result = flow::run_job(
            &deps,
            &job,
            &mut |event| {
                if !send_failed && let Err(e) = link.send(&FromHelper::Event { event }) {
                    tracing::warn!(error = %e, "an event could not be sent");
                    send_failed = true;
                }
            },
            &cancel,
        );
        done.store(true, Ordering::Release);
        let sent = link.send(&FromHelper::Result {
            result: result.clone(),
        });
        let _ = watcher.join();
        tracing::info!(outcomes = ?result.outcomes, "job finished");
        match sent {
            Ok(()) => exit::OK,
            Err(e) => {
                tracing::error!(error = %e, "the result could not be sent");
                exit::PIPE
            }
        }
    }
}
