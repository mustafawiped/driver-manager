//! IPC commands (CONTRACTS.md section 18). Thin: validate, call `dm-pipeline`, map
//! errors. Phase 2 has the three read-only inventory commands. The inventory calls run on
//! tokio's blocking pool (`dm_pipeline::inventory`); these async commands only await them
//! and touch in-memory state.

use std::sync::Arc;

use dm_core::{
    error::{AppError, ErrorCode},
    ids::DeviceId,
    ipc::{DeviceDetail, InventorySnapshot, ScanOptions},
    system::SystemInfo,
};
use dm_pipeline::inventory;
use tauri::State;

use crate::state::AppState;

#[tauri::command]
pub async fn get_system_info(state: State<'_, AppState>) -> Result<SystemInfo, AppError> {
    inventory::system_info(Arc::clone(&state.hardware)).await
}

/// Scans and keeps the result unless a scan that started later has already stored its own,
/// so the backend holds the snapshot the UI shows (ARCHITECTURE.md 17). Each caller still
/// gets its own scan's result; the UI drops results of scans it has superseded.
#[tauri::command]
pub async fn scan_devices(
    state: State<'_, AppState>,
    options: ScanOptions,
) -> Result<InventorySnapshot, AppError> {
    let generation = state.begin_scan();
    tracing::info!(
        scan = generation,
        include_not_present = options.include_not_present,
        "device scan requested"
    );
    let snapshot = inventory::scan(Arc::clone(&state.hardware), options).await?;
    if !state.store_snapshot(generation, snapshot.clone()) {
        tracing::info!(
            scan = generation,
            "scan result not kept: a later scan has finished"
        );
    }
    Ok(snapshot)
}

#[tauri::command]
pub async fn get_device_detail(
    state: State<'_, AppState>,
    device_id: DeviceId,
) -> Result<DeviceDetail, AppError> {
    let result = state.device_detail(&device_id);
    if let Err(e) = &result
        && e.code == ErrorCode::NotFound
    {
        // The instance part of an ID can be a serial number (ARCHITECTURE.md 16).
        tracing::warn!(device_id = %device_id.redacted(), "device detail: device not in the current scan");
    }
    result
}
