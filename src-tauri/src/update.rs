//! Updates of the app itself (`check_update`, `install_update`): the updater plugin reads
//! `latest.json` of the newest GitHub release, checks the installer's signature against
//! the public key in `tauri.conf.json`, and runs the MSI. On Windows the installer closes
//! the app.

use std::sync::{Mutex, PoisonError};

use dm_core::{
    error::{AppError, ErrorCode},
    ipc::{UpdateEvent, UpdateInfo},
    ts,
};
use tauri::{AppHandle, State, ipc::Channel};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::state::{ActivityKind, AppState};

/// The release the last `check_update` found; `install_update` installs it.
#[derive(Default)]
pub struct PendingUpdate(Mutex<Option<Update>>);

fn check_failed(e: &tauri_plugin_updater::Error) -> AppError {
    AppError::new(
        ErrorCode::Network,
        ts!(tr: "Güncellemeler denetlenemedi. İnternet bağlantınızı denetleyip yeniden deneyin.", en: "Updates could not be checked. Check your internet connection and try again."),
    )
    .with_detail(e.to_string())
}

fn install_failed(e: &tauri_plugin_updater::Error) -> AppError {
    if matches!(e, tauri_plugin_updater::Error::Minisign(_)) {
        return AppError::new(
            ErrorCode::SignatureInvalid,
            ts!(tr: "İndirilen güncellemenin imzası doğrulanamadı; kurulmadı.", en: "The downloaded update's signature could not be verified; it was not installed."),
        )
        .with_detail(e.to_string());
    }
    AppError::new(
        ErrorCode::Network,
        ts!(tr: "Güncelleme indirilemedi ya da kurulamadı.", en: "The update could not be downloaded or installed."),
    )
    .with_detail(e.to_string())
}

/// `check_update`: the newer release, or `None` when this version is the newest.
#[tauri::command]
pub async fn check_update(
    app: AppHandle,
    pending: State<'_, PendingUpdate>,
) -> Result<Option<UpdateInfo>, AppError> {
    let updater = app.updater().map_err(|e| check_failed(&e))?;
    let found = updater.check().await.map_err(|e| {
        tracing::warn!(error = %e, "update check failed");
        check_failed(&e)
    })?;
    let info = found.as_ref().map(|u| UpdateInfo {
        version: u.version.clone(),
        current_version: u.current_version.clone(),
        notes: u.body.clone().filter(|b| !b.trim().is_empty()),
    });
    match &info {
        Some(i) => tracing::info!(version = %i.version, "update available"),
        None => tracing::info!("no update available"),
    }
    *pending.0.lock().unwrap_or_else(PoisonError::into_inner) = found;
    Ok(info)
}

/// `install_update`: downloads the release `check_update` found, verifies it and runs its
/// installer, which closes the app on Windows. Refused with `Busy` while a scan, a search
/// or a job runs, and none of them can start while it downloads.
#[tauri::command]
pub async fn install_update(
    app: AppHandle,
    state: State<'_, AppState>,
    pending: State<'_, PendingUpdate>,
    on_event: Channel<UpdateEvent>,
) -> Result<(), AppError> {
    let update = pending
        .0
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
        .ok_or_else(|| {
            AppError::new(
                ErrorCode::NotFound,
                ts!(tr: "Kurulacak bir güncelleme yok. Önce güncellemeleri denetleyin.", en: "There is no update to install. Check for updates first."),
            )
        })?;
    let _activity = state.begin_activity(ActivityKind::Job)?;
    tracing::info!(version = %update.version, "installing update");
    let mut done: u64 = 0;
    let progress = on_event.clone();
    update
        .download_and_install(
            move |chunk, total| {
                done += chunk as u64;
                let _ = progress.send(UpdateEvent::Downloading {
                    done: u32::try_from(done).unwrap_or(u32::MAX),
                    total: total.map(|t| u32::try_from(t).unwrap_or(u32::MAX)),
                });
            },
            move || {
                tracing::info!("update downloaded and verified");
                let _ = on_event.send(UpdateEvent::Installing);
            },
        )
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "update failed");
            install_failed(&e)
        })?;
    // Reached only where the installer does not close the app itself.
    app.restart();
}
