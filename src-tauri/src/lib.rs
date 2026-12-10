//! The composition root (ARCHITECTURE.md section 5): builds the platform implementations
//! of the `dm-core` traits, hands them to `dm-pipeline` through the commands, and runs
//! the Tauri app.

mod commands;
mod logging;
mod state;

use std::sync::Arc;

use dm_core::platform::HardwareInventory;
use tauri::{Manager, RunEvent};

use crate::state::AppState;

#[cfg(windows)]
fn hardware_inventory() -> Arc<dyn HardwareInventory> {
    Arc::new(dm_windows::WindowsInventory::new())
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
        .setup(|app| {
            app.manage(AppState::new(hardware_inventory()));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_system_info,
            commands::scan_devices,
            commands::get_device_detail,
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
