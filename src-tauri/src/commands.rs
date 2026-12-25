//! IPC commands (CONTRACTS.md section 18). Thin: validate, call `dm-pipeline`, map
//! errors. Phase 2 has the read-only inventory commands; Phase 3 adds sources, settings,
//! the allow-list and the search; Phase 4 plans, jobs, history, logs and restore status;
//! Phase 5 link-outs, backup deletion and the logs folder. Blocking work (inventory, files) runs on tokio's blocking
//! pool; no `std::sync` lock is held across an `.await`.

use dm_core::ts;
use std::sync::{Arc, PoisonError};

use dm_core::{
    error::{AppError, ErrorCode},
    history::HistoryEntry,
    ids::{DeviceId, HistoryId, JobId, LinkId},
    ipc::{
        AllowedHost, DeviceDetail, DeviceDriverRequest, HistoryQuery, HostPurpose,
        InventorySnapshot, LogQuery, LogRecord, PlanRequest, RestoreStatus, RollbackRequest,
        ScanOptions, SearchEvent, SearchRequest, SearchSummary,
    },
    job::{JobEvent, JobSummary},
    lang::Language,
    plan::{Confirmation, InstallPlan},
    settings::Settings,
    source::SourceInfo,
    system::SystemInfo,
};
use dm_pipeline::{
    inventory,
    jobs::JobSink,
    persist,
    search::{EventSink, SearchConfig, SearchInput},
    settings as settings_file,
};
use tauri::{State, ipc::Channel};

use crate::state::{ActivityKind, AppState};

/// A blocking task's panic, as an `AppError`.
pub(crate) fn join_error(e: tokio::task::JoinError) -> AppError {
    AppError::new(
        ErrorCode::Internal,
        ts!(tr: "Bir iç görev başarısız oldu.", en: "An internal task failed."),
    )
    .with_detail(e.to_string())
}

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
    let _scan = state.begin_activity(ActivityKind::Scan)?;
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
        return Ok(snapshot);
    }
    // Devices whose driver did not change keep their search results (store_snapshot).
    Ok(state.with_search_results(generation, snapshot))
}

#[tauri::command]
pub async fn get_device_detail(
    state: State<'_, AppState>,
    device_id: DeviceId,
) -> Result<DeviceDetail, AppError> {
    let result = match state.device_detail(&device_id) {
        Ok(detail) => Ok(with_history(&state, detail).await),
        Err(e) => Err(e),
    };
    if let Err(e) = &result
        && e.code == ErrorCode::NotFound
    {
        // The instance part of an ID can be a serial number (ARCHITECTURE.md 16).
        tracing::warn!(device_id = %device_id.redacted(), "device detail: device not in the current scan");
    }
    result
}

/// `list_sources`: every source of this build, with whether it is on.
#[tauri::command]
pub async fn list_sources(state: State<'_, AppState>) -> Result<Vec<SourceInfo>, AppError> {
    let descriptors = state
        .sources
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .descriptors();
    Ok(settings_file::source_infos(&descriptors, &state.settings()))
}

#[tauri::command]
pub async fn get_settings(state: State<'_, AppState>) -> Result<Settings, AppError> {
    Ok(state.settings())
}

/// `set_settings`: validates and writes `settings.json`, then applies the settings. A
/// change of the Catalog concurrency rebuilds the Catalog source; a running search keeps
/// the one it started with. A change of language is refused while a search or job runs,
/// and drops the stored search results.
#[tauri::command]
pub async fn set_settings(
    state: State<'_, AppState>,
    settings: Settings,
) -> Result<Settings, AppError> {
    settings.validate()?;
    state.check_language_change(&settings)?;
    if let Some(dir) = state.data_dir.clone() {
        let to_save = settings.clone();
        tokio::task::spawn_blocking(move || {
            settings_file::save_settings(&settings_file::settings_path(&dir), &to_save)
        })
        .await
        .map_err(join_error)??;
    }
    state
        .sources
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .set_catalog_concurrency(settings.catalog_concurrency)?;
    *state
        .settings
        .write()
        .unwrap_or_else(PoisonError::into_inner) = settings.clone();
    state.apply_language();
    Ok(settings)
}

/// `get_language`: the language the app uses now, after "Follow Windows" is resolved.
#[tauri::command]
pub async fn get_language(state: State<'_, AppState>) -> Result<Language, AppError> {
    Ok(state.language())
}

/// `get_allowlist`: the compiled-in allow-list, read-only.
#[tauri::command]
pub async fn get_allowlist(_state: State<'_, AppState>) -> Result<Vec<AllowedHost>, AppError> {
    Ok(dm_sources::allowlist().to_vec())
}

/// `open_link`: opens, in the default browser, a vendor or companion-software page that a
/// device detail showed. The URL comes from backend state, never from the page, and must
/// still be a plain `https` URL on a `linkOut` row of the allow-list (ARCHITECTURE.md 4.4).
#[tauri::command]
pub async fn open_link(state: State<'_, AppState>, link_id: LinkId) -> Result<(), AppError> {
    let Some(url) = state.link_url(&link_id) else {
        tracing::info!(link = %link_id.0, "open_link: unknown link");
        return Err(AppError::new(
            ErrorCode::NotFound,
            ts!(tr: "Bu bağlantı artık kullanılamıyor.", en: "This link can no longer be used."),
        ));
    };
    if !link_allowed(&url) {
        tracing::warn!(link = %link_id.0, "open_link: the link is not on the allow-list");
        return Err(AppError::new(
            ErrorCode::HostNotAllowed,
            ts!(tr: "Bu bağlantı, uygulamanın açmadığı bir siteye gidiyor.", en: "This link goes to a site the app does not open."),
        ));
    }
    tracing::info!(link = %link_id.0, "opening a vendor page");
    tokio::task::spawn_blocking(move || dm_windows::shell::open_https_url(&url))
        .await
        .map_err(join_error)?
        .map_err(|e| {
            AppError::new(
                ErrorCode::Internal,
                ts!(tr: "Tarayıcı açılamadı.", en: "The browser could not open."),
            )
            .with_detail(e.to_string())
        })
}

/// A plain `https` URL whose host is on a `linkOut` row of the allow-list.
fn link_allowed(url: &str) -> bool {
    if !dm_windows::shell::is_safe_https_url(url) {
        return false;
    }
    let host = url["https://".len()..]
        .split(['/', '?', '#'])
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    dm_sources::allowlist()
        .iter()
        .any(|row| row.purpose == HostPurpose::LinkOut && row.host.eq_ignore_ascii_case(&host))
}

/// `open_logs_folder`: opens the app's log folder in Explorer (Phase 5).
#[tauri::command]
pub async fn open_logs_folder(_state: State<'_, AppState>) -> Result<(), AppError> {
    let Some(dir) = crate::logging::default_dir() else {
        return Err(AppError::new(
            ErrorCode::NotFound,
            ts!(tr: "Bu bilgisayarda günlük klasörünün yeri bilinmiyor.", en: "The location of the log folder on this PC is not known."),
        ));
    };
    tokio::task::spawn_blocking(move || {
        std::fs::create_dir_all(&dir)?;
        dm_windows::shell::open_folder(&dir).map_err(std::io::Error::other)
    })
    .await
    .map_err(join_error)?
    .map_err(|e| {
        AppError::new(
            ErrorCode::Internal,
            ts!(tr: "Günlük klasörü açılamadı.", en: "The logs folder could not open."),
        )
        .with_detail(e.to_string())
    })
}

/// `plan_install`: the install or dry-run plan for the chosen candidates of the stored
/// search results (CONTRACTS.md 18, the `PlanRequest` rule). Changes nothing.
#[tauri::command]
pub async fn plan_install(
    state: State<'_, AppState>,
    request: PlanRequest,
) -> Result<InstallPlan, AppError> {
    state.ensure_no_job()?;
    let snapshot = state.plan_snapshot();
    state
        .jobs
        .plan_install(state.world(&snapshot), request)
        .await
}

/// `plan_rollback`: the plan that undoes one history entry. Changes nothing.
#[tauri::command]
pub async fn plan_rollback(
    state: State<'_, AppState>,
    request: RollbackRequest,
) -> Result<InstallPlan, AppError> {
    state.ensure_no_job()?;
    let snapshot = state.plan_snapshot();
    state
        .jobs
        .plan_rollback(state.world(&snapshot), request)
        .await
}

/// `plan_delete_backup`: the plan that deletes the driver backup of one history entry
/// (Phase 5). Changes nothing; `execute_plan` runs it.
#[tauri::command]
pub async fn plan_delete_backup(
    state: State<'_, AppState>,
    history_id: HistoryId,
) -> Result<InstallPlan, AppError> {
    state.ensure_no_job()?;
    let snapshot = state.plan_snapshot();
    state
        .jobs
        .plan_delete_backup(state.world(&snapshot), history_id)
        .await
}

/// `plan_remove`: the plan that removes the driver a device uses (12.7). Changes nothing.
#[tauri::command]
pub async fn plan_remove(
    state: State<'_, AppState>,
    request: DeviceDriverRequest,
) -> Result<InstallPlan, AppError> {
    state.ensure_no_job()?;
    let snapshot = state.plan_snapshot();
    state
        .jobs
        .plan_remove(state.world(&snapshot), request)
        .await
}

/// `plan_reinstall`: the plan that installs a device's own driver again (12.7). Changes
/// nothing.
#[tauri::command]
pub async fn plan_reinstall(
    state: State<'_, AppState>,
    request: DeviceDriverRequest,
) -> Result<InstallPlan, AppError> {
    state.ensure_no_job()?;
    let snapshot = state.plan_snapshot();
    state
        .jobs
        .plan_reinstall(state.world(&snapshot), request)
        .await
}

/// `execute_plan`: runs a confirmed plan (7.3). `JobEvent::Started` comes first and
/// carries the job ID for `cancel_job`. A dry run downloads and checks the packages and
/// changes nothing; anything else asks Windows for elevation once and runs the helper.
#[tauri::command]
pub async fn execute_plan(
    state: State<'_, AppState>,
    confirmation: Confirmation,
    on_event: Channel<JobEvent>,
) -> Result<JobSummary, AppError> {
    let _job = state.begin_activity(ActivityKind::Job)?;
    let snapshot = state.plan_snapshot();
    let sources = state
        .sources
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .sources();
    let sink: JobSink = Arc::new(move |event| {
        if let Err(e) = on_event.send(event) {
            tracing::debug!(error = %e, "job event not delivered: the window is gone");
        }
    });
    state
        .jobs
        .execute_plan(state.world(&snapshot), &sources, confirmation, sink)
        .await
}

/// `cancel_search`: stops the running update search. Its sources stop at their next
/// budget check and keep what they found; `search_updates` still returns the summary.
/// Returns whether a search was running.
#[tauri::command]
pub async fn cancel_search(state: State<'_, AppState>) -> Result<bool, AppError> {
    Ok(state.search.cancel())
}

/// `cancel_job`: stops the running job before its next irreversible step.
#[tauri::command]
pub async fn cancel_job(state: State<'_, AppState>, job_id: JobId) -> Result<(), AppError> {
    state.jobs.cancel_job(&job_id)
}

/// `list_history`: the helper's history, newest first as the query asks.
#[tauri::command]
pub async fn list_history(
    state: State<'_, AppState>,
    query: HistoryQuery,
) -> Result<Vec<HistoryEntry>, AppError> {
    state.jobs.list_history(query).await
}

/// `list_log`: records of the app's and the helper's JSON-line logs.
#[tauri::command]
pub async fn list_log(
    state: State<'_, AppState>,
    query: LogQuery,
) -> Result<Vec<LogRecord>, AppError> {
    state.jobs.list_log(query).await
}

/// `get_restore_status`: whether System Protection is on for the system drive and the
/// newest restore point, read unelevated.
#[tauri::command]
pub async fn get_restore_status(state: State<'_, AppState>) -> Result<RestoreStatus, AppError> {
    state.jobs.restore_status().await
}

/// `search_updates`: searches the devices of the stored snapshot with every enabled
/// source, streams `SearchEvent`s to `on_event`, and returns the summary. Fails with
/// `InvalidInput` until the privacy notice is accepted (D14), `NotFound` before the first
/// scan, and `Busy` while another search runs.
#[tauri::command]
pub async fn search_updates(
    state: State<'_, AppState>,
    request: SearchRequest,
    on_event: Channel<SearchEvent>,
) -> Result<SearchSummary, AppError> {
    let settings = state.settings();
    dm_pipeline::settings::ensure_search_allowed(&settings)?;
    let _search = state.begin_activity(ActivityKind::Search)?;
    let (generation, snapshot) = state.snapshot()?;
    let sources = state
        .sources
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .sources();
    let input = SearchInput {
        snapshot,
        generation,
        settings,
        sources,
        request,
        config: SearchConfig::default(),
    };
    let sink: EventSink = Arc::new(move |event| {
        if let Err(e) = on_event.send(event) {
            tracing::debug!(error = %e, "search event not delivered: the window is gone");
        }
    });
    let summary = state.search.run(input, sink).await?;
    state.search_finished();
    if let Some(dir) = state.data_dir.clone() {
        let records = state.search.freshness_records();
        let saved = tokio::task::spawn_blocking(move || {
            persist::save_freshness(&dir.join(persist::FRESHNESS_FILE), &records)
        })
        .await
        .map_err(join_error)?;
        if let Err(e) = saved {
            tracing::warn!(error = %e, "freshness records not saved");
        }
    }
    Ok(summary)
}

/// Adds the device's own history entries (newest first) and the D12 note: the device no
/// longer uses the driver this app installed. A history that cannot be read leaves both
/// empty; the History view reports the error.
pub(crate) async fn with_history(state: &AppState, mut detail: DeviceDetail) -> DeviceDetail {
    let query = HistoryQuery {
        device: Some(detail.view.device.id.clone()),
        limit: None,
    };
    match state.jobs.list_history(query).await {
        Ok(entries) => {
            detail.view.changed_since_install =
                dm_pipeline::history::changed_since_install(&detail.view.device, &entries);
            detail.history = entries;
        }
        Err(e) => tracing::warn!(error = %e, "device detail: history not read"),
    }
    detail
}

#[cfg(test)]
mod tests {
    use super::{HostPurpose, link_allowed};

    #[test]
    fn only_https_links_to_link_out_hosts_open() {
        let link_out = dm_sources::allowlist()
            .iter()
            .find(|r| r.purpose == HostPurpose::LinkOut)
            .expect("the allow-list has link-out rows");
        assert!(link_allowed(&format!("https://{}/drivers", link_out.host)));
        assert!(link_allowed(&format!(
            "https://{}/x?y=1",
            link_out.host.to_ascii_uppercase()
        )));
        assert!(!link_allowed(&format!("http://{}/drivers", link_out.host)));
        assert!(!link_allowed(&format!(
            "https://user@{}/drivers",
            link_out.host
        )));
        assert!(!link_allowed("https://example.com/drivers"));
        // A metadata-only host is not a page the app opens.
        if let Some(meta) = dm_sources::allowlist().iter().find(|r| {
            r.purpose == HostPurpose::Metadata
                && !dm_sources::allowlist()
                    .iter()
                    .any(|o| o.purpose == HostPurpose::LinkOut && o.host == r.host)
        }) {
            assert!(!link_allowed(&format!("https://{}/", meta.host)));
        }
    }
}
