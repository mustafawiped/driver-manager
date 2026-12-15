//! `WindowsUpdateAgent` for Windows: the Windows Update Agent's driver search
//! (ARCHITECTURE.md 9.2, D34, D37). Unprivileged. Each search runs on its own thread with
//! its own COM apartment, through `IUpdateSearcher::BeginSearch`, and is aborted with
//! `ISearchJob::RequestAbort` when its budget stops it.
//!
//! Only searches: never registers an update service (`IUpdateServiceManager` is not used),
//! never creates a downloader or installer, never changes a Windows Update setting.

use std::{
    sync::mpsc::{self, RecvTimeoutError, SyncSender},
    time::{Duration, Instant},
};

use dm_core::{
    error::PlatformError,
    platform::{Budget, WindowsUpdateAgent, WuaDriverOffer, WuaQuery, WuaServer},
    version::DriverDate,
};
use windows::{
    Win32::System::{
        Com::{CLSCTX_INPROC_SERVER, CoCreateInstance},
        UpdateAgent::{
            ISearchJob, IUpdate, IUpdate3, IUpdateIdentity, IUpdateSearcher, IUpdateSession,
            IWindowsDriverUpdate, IWindowsDriverUpdate4, IWindowsDriverUpdateEntry,
            IWindowsDriverUpdateEntryCollection, OperationResultCode, ServerSelection,
            UpdateSession, orcAborted, orcSucceeded, orcSucceededWithErrors, ssDefault,
            ssWindowsUpdate,
        },
        Variant::VARIANT,
    },
    core::{BSTR, Interface},
};

use crate::{com::ComApartment, devprop::filetime_to_date};

/// The name the searches carry in the Windows Update logs.
const CLIENT_APPLICATION_ID: &str = "Driver Manager";

/// How often the search thread asks `ISearchJob::IsCompleted` and checks the budget.
const POLL: Duration = Duration::from_millis(200);
/// After an abort, how long the search thread waits for WUA to wind the search down before
/// it releases the job anyway.
const ABORT_GRACE: Duration = Duration::from_secs(10);
/// After the budget stops a search, how long the caller waits for the search thread to
/// confirm before it returns on its own (the thread may be stuck in a COM call).
const CALLER_GRACE: Duration = Duration::from_secs(2);

/// `E_ABORT`: WUA reports the search aborted, but this search did not ask for it.
const E_ABORT: u32 = 0x8000_4004;
/// `E_FAIL`: WUA reports the search failed without an error code.
const E_FAIL: u32 = 0x8000_4005;
/// `ERROR_INTERNAL_ERROR`: the search thread could not start or died.
const ERROR_INTERNAL_ERROR: u32 = 1359;

/// HRESULTs retried with backoff (ARCHITECTURE.md 9.2): `0x80248001` (data store in use,
/// meaning unverified) and `0x8024402D`. This implementation owns the retries; callers do
/// not retry.
const RETRIED: [u32; 2] = [0x8024_8001, 0x8024_402D];

pub(crate) fn is_retried(code: u32) -> bool {
    RETRIED.contains(&code)
}

/// Waits before attempt `attempt + 1` (attempt counts from 1): 2 s, then 6 s, then 18 s.
pub(crate) fn backoff(attempt: u32) -> Duration {
    Duration::from_secs(2 * 3u64.pow(attempt.saturating_sub(1).min(5)))
}

/// The Windows Update Agent driver search.
#[derive(Debug, Clone, Copy)]
pub struct WindowsUpdateSearcher {
    max_attempts: u32,
}

impl Default for WindowsUpdateSearcher {
    fn default() -> Self {
        Self { max_attempts: 3 }
    }
}

impl WindowsUpdateSearcher {
    /// Retries `0x80248001` and `0x8024402D` up to three attempts in all, inside the budget.
    pub fn new() -> Self {
        Self::default()
    }

    /// The same with at most `attempts` attempts (at least 1). With 1, every failure goes
    /// straight to the caller, for a caller that retries on its own.
    pub fn with_max_attempts(attempts: u32) -> Self {
        Self {
            max_attempts: attempts.max(1),
        }
    }
}

impl WindowsUpdateAgent for WindowsUpdateSearcher {
    fn search_drivers(
        &self,
        query: &WuaQuery,
        budget: &Budget,
    ) -> Result<Vec<WuaDriverOffer>, PlatformError> {
        if let Some(reason) = budget.stop_reason(Instant::now()) {
            return Err(PlatformError::stopped(
                "IUpdateSearcher::BeginSearch",
                reason,
            ));
        }
        let mut attempt = 1;
        loop {
            let started = Instant::now();
            let result = search_once(*query, budget);
            match &result {
                Ok(offers) => tracing::info!(
                    optional = query.optional,
                    server = ?query.server,
                    offers = offers.len(),
                    attempt,
                    elapsed_ms = started.elapsed().as_millis() as u64,
                    "Windows Update driver search finished"
                ),
                Err(e) => tracing::warn!(
                    optional = query.optional,
                    server = ?query.server,
                    error = %e,
                    attempt,
                    elapsed_ms = started.elapsed().as_millis() as u64,
                    "Windows Update driver search failed"
                ),
            }
            let Err(e) = &result else {
                return result;
            };
            if !is_retried(e.code) || attempt >= self.max_attempts {
                return result;
            }
            let delay = backoff(attempt);
            let now = Instant::now();
            if budget.stop_reason(now).is_some() || now + delay >= budget.deadline {
                // No time left for another attempt: the caller gets the real failure.
                return result;
            }
            if let Some(reason) = sleep_within(budget, delay) {
                return Err(PlatformError::stopped(
                    "IUpdateSearcher::BeginSearch",
                    reason,
                ));
            }
            attempt += 1;
        }
    }
}

/// Sleeps `delay` in short slices; returns early with the reason when the budget stops.
fn sleep_within(budget: &Budget, delay: Duration) -> Option<dm_core::search::StopReason> {
    let end = Instant::now() + delay;
    loop {
        let now = Instant::now();
        if let Some(reason) = budget.stop_reason(now) {
            return Some(reason);
        }
        if now >= end {
            return None;
        }
        std::thread::sleep((end - now).min(POLL));
    }
}

type Reply = Result<Vec<WuaDriverOffer>, PlatformError>;

/// One search on its own thread. Returns when the thread reports, or shortly after the
/// budget stops it even if the thread does not.
fn search_once(query: WuaQuery, budget: &Budget) -> Reply {
    let (tx, rx) = mpsc::sync_channel::<Reply>(1);
    let thread_budget = budget.clone();
    std::thread::Builder::new()
        .name("dm-wua".into())
        .spawn(move || {
            let result = search_thread(query, &thread_budget, &tx);
            // An early "stopped" reply may already fill the channel, or the caller may
            // have left; either way this one is not needed.
            let _ = tx.try_send(result);
        })
        .map_err(|e| PlatformError {
            api: "std::thread::spawn",
            code: ERROR_INTERNAL_ERROR,
            message: format!("cannot start the Windows Update search thread: {e}"),
        })?;
    let mut stopped_at: Option<(Instant, dm_core::search::StopReason)> = None;
    loop {
        match rx.recv_timeout(POLL) {
            Ok(reply) => return reply,
            Err(RecvTimeoutError::Disconnected) => {
                return Err(PlatformError {
                    api: "IUpdateSearcher::BeginSearch",
                    code: ERROR_INTERNAL_ERROR,
                    message: "the Windows Update search thread ended without a result".into(),
                });
            }
            Err(RecvTimeoutError::Timeout) => {
                let now = Instant::now();
                match stopped_at {
                    None => {
                        if let Some(reason) = budget.stop_reason(now) {
                            stopped_at = Some((now, reason));
                        }
                    }
                    Some((at, reason)) if now - at >= CALLER_GRACE => {
                        tracing::warn!(
                            "the Windows Update search thread did not stop in time; left to finish"
                        );
                        return Err(PlatformError::stopped("ISearchJob::RequestAbort", reason));
                    }
                    Some(_) => {}
                }
            }
        }
    }
}

fn com_error(api: &'static str, e: &windows::core::Error) -> PlatformError {
    PlatformError {
        api,
        code: e.code().0 as u32,
        message: e.message(),
    }
}

/// The search thread: joins the MTA, searches, maps the results. Every COM object is
/// released inside `search_in_apartment`, before the apartment is left.
fn search_thread(query: WuaQuery, budget: &Budget, tx: &SyncSender<Reply>) -> Reply {
    let _apartment = ComApartment::multithreaded().map_err(|e| com_error("CoInitializeEx", &e))?;
    search_in_apartment(query, budget, tx)
}

fn server_selection(server: WuaServer) -> ServerSelection {
    match server {
        WuaServer::WindowsUpdate => ssWindowsUpdate,
        WuaServer::Default => ssDefault,
    }
}

fn search_in_apartment(query: WuaQuery, budget: &Budget, tx: &SyncSender<Reply>) -> Reply {
    let client = BSTR::from(CLIENT_APPLICATION_ID);
    // SAFETY: UpdateSession is the documented in-process CLSID of IUpdateSession; this
    // thread is in the MTA.
    let session: IUpdateSession =
        unsafe { CoCreateInstance(&UpdateSession, None, CLSCTX_INPROC_SERVER) }
            .map_err(|e| com_error("CoCreateInstance(UpdateSession)", &e))?;
    // SAFETY: `session` is live; `client` is a valid BSTR for the call.
    unsafe { session.SetClientApplicationID(&client) }
        .map_err(|e| com_error("IUpdateSession::SetClientApplicationID", &e))?;
    // SAFETY: `session` is live.
    let searcher: IUpdateSearcher = unsafe { session.CreateUpdateSearcher() }
        .map_err(|e| com_error("IUpdateSession::CreateUpdateSearcher", &e))?;
    // SAFETY: `searcher` is live; `client` is a valid BSTR. These set properties of this
    // searcher object only, not Windows Update settings.
    unsafe { searcher.SetClientApplicationID(&client) }
        .map_err(|e| com_error("IUpdateSearcher::SetClientApplicationID", &e))?;
    // SAFETY: `searcher` is live; the value is a documented ServerSelection.
    unsafe { searcher.SetServerSelection(server_selection(query.server)) }
        .map_err(|e| com_error("IUpdateSearcher::put_ServerSelection", &e))?;

    let criteria = BSTR::from(query.criteria());
    let state = VARIANT::default();
    // WUA refuses a null callback (E_POINTER, seen on this PC); this one does nothing, and
    // this thread polls the job instead.
    let callback = callback::new();
    // SAFETY: `searcher` and `callback` are live; `criteria` and `state` (VT_EMPTY) are
    // valid for the call.
    let job: ISearchJob = unsafe { searcher.BeginSearch(&criteria, &callback, &state) }
        .map_err(|e| com_error("IUpdateSearcher::BeginSearch", &e))?;

    loop {
        let done = get(&job, ISearchJob::IsCompleted)
            .map_err(|e| com_error("ISearchJob::IsCompleted", &e))?;
        if done.0 != 0 {
            break;
        }
        if let Some(reason) = budget.stop_reason(Instant::now()) {
            let stopped = PlatformError::stopped("ISearchJob::RequestAbort", reason);
            if let Err(e) = get(&job, ISearchJob::RequestAbort) {
                tracing::warn!(error = %e, "ISearchJob::RequestAbort failed");
            }
            // Tell the caller now; then wind the job down on this thread.
            let _ = tx.try_send(Err(stopped.clone()));
            let aborted = Instant::now();
            while aborted.elapsed() < ABORT_GRACE
                && get(&job, ISearchJob::IsCompleted).is_ok_and(|d| d.0 == 0)
            {
                std::thread::sleep(POLL);
            }
            // SAFETY: `searcher` and `job` are live; EndSearch releases the search's
            // resources whatever its outcome.
            let _ = unsafe { searcher.EndSearch(&job) };
            let _ = get(&job, ISearchJob::CleanUp);
            tracing::info!(
                reason = ?reason,
                wind_down_ms = aborted.elapsed().as_millis() as u64,
                "Windows Update driver search aborted"
            );
            return Err(stopped);
        }
        std::thread::sleep(POLL);
    }

    // SAFETY: `searcher` and `job` are live and the job is complete.
    let ended = unsafe { searcher.EndSearch(&job) };
    // CleanUp releases the job's callback.
    let _ = get(&job, ISearchJob::CleanUp);
    let result = ended.map_err(|e| com_error("IUpdateSearcher::EndSearch", &e))?;
    // SAFETY: `result` is live.
    let code =
        unsafe { result.ResultCode() }.map_err(|e| com_error("ISearchResult::ResultCode", &e))?;
    check_result_code(code)?;
    // SAFETY: `result` is live.
    let updates =
        unsafe { result.Updates() }.map_err(|e| com_error("ISearchResult::Updates", &e))?;
    // SAFETY: `updates` is live.
    let count =
        unsafe { updates.Count() }.map_err(|e| com_error("IUpdateCollection::Count", &e))?;
    let mut raw = Vec::new();
    for index in 0..count {
        // SAFETY: `updates` is live and `index` is below its count.
        let update = match unsafe { updates.get_Item(index) } {
            Ok(update) => update,
            Err(e) => {
                tracing::warn!(index, error = %e, "Windows Update result unreadable; skipped");
                continue;
            }
        };
        match read_update(&update, query.optional) {
            Ok(Some(u)) => raw.push(u),
            Ok(None) => {}
            Err(e) => {
                tracing::warn!(index, error = %e, "Windows Update result unreadable; skipped")
            }
        }
    }
    Ok(offers(raw))
}

fn check_result_code(code: OperationResultCode) -> Result<(), PlatformError> {
    if code == orcSucceeded {
        Ok(())
    } else if code == orcSucceededWithErrors {
        tracing::warn!("Windows Update search succeeded with errors; results kept");
        Ok(())
    } else if code == orcAborted {
        Err(PlatformError {
            api: "ISearchResult::ResultCode",
            code: E_ABORT,
            message: "Windows Update aborted the search".into(),
        })
    } else {
        Err(PlatformError {
            api: "ISearchResult::ResultCode",
            code: E_FAIL,
            message: format!("Windows Update search ended with result code {}", code.0),
        })
    }
}

/// The driver fields of one update or one of its entries, as WUA reports them.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct RawEntry {
    pub hardware_id: String,
    pub provider: String,
    pub manufacturer: String,
    pub model: String,
    pub class: String,
    /// `DriverVerDate`, an OLE Automation date.
    pub ver_date: Option<f64>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct RawUpdate {
    pub update_id: String,
    pub revision: i32,
    pub title: String,
    pub browse_only: bool,
    /// `WindowsDriverUpdateEntries`, or the update's own fields when it has none.
    pub entries: Vec<RawEntry>,
}

/// Calls a COM property getter that takes no arguments besides the object.
fn get<T, R>(
    object: &T,
    getter: unsafe fn(&T) -> windows::core::Result<R>,
) -> windows::core::Result<R> {
    // SAFETY: `getter` is a property getter of `object`'s interface and `object` is a live
    // interface pointer for the whole call; the getter takes no other arguments.
    unsafe { getter(object) }
}

/// A string property; empty when unreadable.
fn text<T>(object: &T, getter: unsafe fn(&T) -> windows::core::Result<BSTR>) -> String {
    get(object, getter)
        .map(|s| s.to_string())
        .unwrap_or_default()
}

/// Reads one search result. `Ok(None)` for a result that is not a driver update.
fn read_update(update: &IUpdate, optional_query: bool) -> windows::core::Result<Option<RawUpdate>> {
    let Ok(driver) = update.cast::<IWindowsDriverUpdate>() else {
        tracing::debug!("a search result is not a driver update; skipped");
        return Ok(None);
    };
    let identity = get(update, IUpdate::Identity)?;
    let update_id = get(&identity, IUpdateIdentity::UpdateID)?.to_string();
    let revision = get(&identity, IUpdateIdentity::RevisionNumber)?;
    let title = get(update, IUpdate::Title)?.to_string();
    let browse_only = match update.cast::<IUpdate3>() {
        Ok(u3) => get(&u3, IUpdate3::BrowseOnly).map_or(optional_query, |b| b.0 != 0),
        // Without IUpdate3 the query decides: BrowseOnly=1 returns only optional updates.
        Err(_) => optional_query,
    };
    let mut entries = Vec::new();
    if let Ok(driver4) = update.cast::<IWindowsDriverUpdate4>()
        && let Ok(collection) = get(&driver4, IWindowsDriverUpdate4::WindowsDriverUpdateEntries)
    {
        let count = get(&collection, IWindowsDriverUpdateEntryCollection::Count).unwrap_or(0);
        for index in 0..count {
            // SAFETY: `collection` is live and `index` is below its count.
            let entry = match unsafe { collection.get_Item(index) } {
                Ok(entry) => entry,
                Err(e) => {
                    tracing::debug!(index, error = %e, "driver update entry unreadable");
                    continue;
                }
            };
            type E = IWindowsDriverUpdateEntry;
            entries.push(RawEntry {
                hardware_id: text(&entry, E::DriverHardwareID),
                provider: text(&entry, E::DriverProvider),
                manufacturer: text(&entry, E::DriverManufacturer),
                model: text(&entry, E::DriverModel),
                class: text(&entry, E::DriverClass),
                ver_date: get(&entry, E::DriverVerDate).ok(),
            });
        }
    }
    if entries.is_empty() {
        type D = IWindowsDriverUpdate;
        entries.push(RawEntry {
            hardware_id: text(&driver, D::DriverHardwareID),
            provider: text(&driver, D::DriverProvider),
            manufacturer: text(&driver, D::DriverManufacturer),
            model: text(&driver, D::DriverModel),
            class: text(&driver, D::DriverClass),
            ver_date: get(&driver, D::DriverVerDate).ok(),
        });
    }
    Ok(Some(RawUpdate {
        update_id,
        revision,
        title,
        browse_only,
        entries,
    }))
}

/// A GUID as the contract wants it: lowercase, without braces.
pub(crate) fn normalize_update_id(id: &str) -> String {
    id.trim()
        .trim_start_matches('{')
        .trim_end_matches('}')
        .to_ascii_lowercase()
}

fn non_empty(s: &str) -> Option<String> {
    let t = s.trim();
    (!t.is_empty()).then(|| t.to_owned())
}

/// Days from 1899-12-30 (the OLE Automation epoch) to 1970-01-01.
const OLE_DAYS_TO_1970: i64 = 25_569;
/// Days from 1601-01-01 (the FILETIME epoch) to 1970-01-01.
const FILETIME_DAYS_TO_1970: i64 = 134_774;
const TICKS_PER_DAY: i64 = 864_000_000_000;

/// The calendar date of an OLE Automation date (days since 1899-12-30; the fraction is the
/// time of day). Dates before 1900 or not finite are absent.
pub(crate) fn ole_date(value: f64) -> Option<DriverDate> {
    if !value.is_finite() || !(1.0..3_000_000.0).contains(&value) {
        return None;
    }
    let days = value.floor() as i64 - OLE_DAYS_TO_1970 + FILETIME_DAYS_TO_1970;
    let ticks = u64::try_from(days.checked_mul(TICKS_PER_DAY)?).ok()?;
    filetime_to_date(ticks)
}

/// One offer per driver entry with a hardware ID, in result order; exact repeats dropped.
pub(crate) fn offers(updates: Vec<RawUpdate>) -> Vec<WuaDriverOffer> {
    let mut out: Vec<WuaDriverOffer> = Vec::new();
    for update in updates {
        let update_id = normalize_update_id(&update.update_id);
        for entry in update.entries {
            let Some(hardware_id) = non_empty(&entry.hardware_id) else {
                tracing::debug!(update_id = %update_id, "driver entry without a hardware ID; skipped");
                continue;
            };
            let offer = WuaDriverOffer {
                update_id: update_id.clone(),
                revision: update.revision,
                title: update.title.trim().to_owned(),
                hardware_id,
                provider: non_empty(&entry.provider),
                manufacturer: non_empty(&entry.manufacturer),
                model: non_empty(&entry.model),
                class: non_empty(&entry.class),
                date: entry.ver_date.and_then(ole_date),
                browse_only: update.browse_only,
            };
            if !out.contains(&offer) {
                out.push(offer);
            }
        }
    }
    out
}

/// A do-nothing `ISearchCompletedCallback`, written by hand: a heap object whose first field
/// points to a static vtable, with an atomic reference count. (The `windows` crate's
/// `#[implement]` macro needs the `windows-core` crate as a direct dependency.)
mod callback {
    use std::{
        ffi::c_void,
        ptr,
        sync::atomic::{AtomicU32, Ordering, fence},
    };

    use windows::{
        Win32::{
            Foundation::{E_NOINTERFACE, E_POINTER, S_OK},
            System::UpdateAgent::{ISearchCompletedCallback, ISearchCompletedCallback_Vtbl},
        },
        core::{GUID, HRESULT, IUnknown, IUnknown_Vtbl, Interface},
    };

    #[repr(C)]
    struct SearchCallback {
        /// First, as COM requires: the interface pointer is the object's address.
        vtable: &'static ISearchCompletedCallback_Vtbl,
        refs: AtomicU32,
    }

    static VTABLE: ISearchCompletedCallback_Vtbl = ISearchCompletedCallback_Vtbl {
        base__: IUnknown_Vtbl {
            QueryInterface: query_interface,
            AddRef: add_ref,
            Release: release,
        },
        Invoke: invoke,
    };

    /// A new callback holding one reference, which the returned interface owns.
    pub(super) fn new() -> ISearchCompletedCallback {
        let object = Box::into_raw(Box::new(SearchCallback {
            vtable: &VTABLE,
            refs: AtomicU32::new(1),
        }));
        // SAFETY: `object` is a live heap object laid out as a COM object of this
        // interface (vtable pointer first), with exactly one reference, which `from_raw`
        // takes over; the vtable's Release frees it.
        unsafe { ISearchCompletedCallback::from_raw(object.cast::<c_void>()) }
    }

    unsafe extern "system" fn query_interface(
        this: *mut c_void,
        iid: *const GUID,
        out: *mut *mut c_void,
    ) -> HRESULT {
        if out.is_null() || iid.is_null() {
            return E_POINTER;
        }
        // SAFETY: COM passes a valid IID pointer (checked non-null above).
        let iid = unsafe { *iid };
        if iid == IUnknown::IID || iid == ISearchCompletedCallback::IID {
            // SAFETY: `this` is a live SearchCallback (COM calls through its own pointer);
            // `out` is a valid out pointer (checked non-null above).
            unsafe {
                add_ref(this);
                *out = this;
            }
            S_OK
        } else {
            // SAFETY: as above.
            unsafe { *out = ptr::null_mut() };
            E_NOINTERFACE
        }
    }

    unsafe extern "system" fn add_ref(this: *mut c_void) -> u32 {
        // SAFETY: `this` is a live SearchCallback: the caller holds a reference.
        let object = unsafe { &*this.cast::<SearchCallback>() };
        object.refs.fetch_add(1, Ordering::Relaxed) + 1
    }

    unsafe extern "system" fn release(this: *mut c_void) -> u32 {
        // SAFETY: `this` is a live SearchCallback: the caller gives up a reference it holds.
        let object = unsafe { &*this.cast::<SearchCallback>() };
        let remaining = object.refs.fetch_sub(1, Ordering::Release) - 1;
        if remaining == 0 {
            fence(Ordering::Acquire);
            // SAFETY: that was the last reference; the object came from Box::into_raw in
            // `new` and nothing can reach it any more.
            drop(unsafe { Box::from_raw(this.cast::<SearchCallback>()) });
        }
        remaining
    }

    unsafe extern "system" fn invoke(
        _this: *mut c_void,
        _job: *mut c_void,
        _args: *mut c_void,
    ) -> HRESULT {
        S_OK
    }

    #[cfg(test)]
    mod tests {
        use windows::Win32::System::UpdateAgent::{
            ISearchCompletedCallbackArgs, ISearchJob, IUpdate,
        };

        use super::*;

        #[test]
        fn the_callback_counts_references_and_answers_query_interface() {
            let callback = new();
            let unknown: IUnknown = callback.cast().expect("IUnknown");
            let again = callback.clone();
            assert!(callback.cast::<IUpdate>().is_err());
            drop(unknown);
            drop(again);
            // SAFETY: `callback` is live; Invoke ignores its arguments.
            unsafe { callback.Invoke(None::<&ISearchJob>, None::<&ISearchCompletedCallbackArgs>) }
                .expect("Invoke");
            drop(callback);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ole_dates_become_calendar_dates() {
        assert_eq!(ole_date(45_658.0), DriverDate::new(2025, 1, 1));
        // The time of day does not move the date.
        assert_eq!(ole_date(45_658.99), DriverDate::new(2025, 1, 1));
        assert_eq!(ole_date(25_569.0), DriverDate::new(1970, 1, 1));
        assert_eq!(ole_date(38_889.0), DriverDate::new(2006, 6, 21));
        for bad in [0.0, -5.0, f64::NAN, f64::INFINITY, 1e12] {
            assert_eq!(ole_date(bad), None, "{bad}");
        }
    }

    #[test]
    fn update_ids_are_lowercase_without_braces() {
        assert_eq!(
            normalize_update_id("{A1B2C3D4-0000-1111-2222-333344445555}"),
            "a1b2c3d4-0000-1111-2222-333344445555"
        );
        assert_eq!(normalize_update_id(" abc "), "abc");
    }

    fn entry(hw: &str) -> RawEntry {
        RawEntry {
            hardware_id: hw.into(),
            provider: "Realtek ".into(),
            manufacturer: String::new(),
            model: "Model".into(),
            class: "Net".into(),
            ver_date: Some(45_658.0),
        }
    }

    #[test]
    fn every_entry_with_a_hardware_id_is_one_offer() {
        let raw = vec![
            RawUpdate {
                update_id: "{AAAA}".into(),
                revision: 7,
                title: " Realtek - Net ".into(),
                browse_only: true,
                entries: vec![
                    entry("PCI\\VEN_10EC&DEV_8168"),
                    entry(""),
                    entry("PCI\\VEN_10EC&DEV_8161"),
                    entry("PCI\\VEN_10EC&DEV_8168"),
                ],
            },
            RawUpdate {
                update_id: "bbbb".into(),
                revision: 1,
                title: "MSI - Firmware".into(),
                browse_only: false,
                entries: vec![RawEntry {
                    hardware_id: "UEFI\\RES_{X}".into(),
                    class: "Firmware".into(),
                    ..Default::default()
                }],
            },
        ];
        let offers = offers(raw);
        assert_eq!(offers.len(), 3);
        assert_eq!(offers[0].update_id, "aaaa");
        assert_eq!(offers[0].revision, 7);
        assert_eq!(offers[0].title, "Realtek - Net");
        assert_eq!(offers[0].hardware_id, "PCI\\VEN_10EC&DEV_8168");
        assert_eq!(offers[0].provider.as_deref(), Some("Realtek"));
        assert_eq!(offers[0].manufacturer, None);
        assert_eq!(offers[0].date, DriverDate::new(2025, 1, 1));
        assert!(offers[0].browse_only);
        assert_eq!(offers[1].hardware_id, "PCI\\VEN_10EC&DEV_8161");
        assert_eq!(offers[2].class.as_deref(), Some("Firmware"));
        assert_eq!(offers[2].date, None);
        assert!(!offers[2].browse_only);
    }

    #[test]
    fn retried_codes_and_backoff() {
        assert!(is_retried(0x8024_402D));
        assert!(is_retried(0x8024_8001));
        assert!(!is_retried(0x0024_8001));
        assert!(!is_retried(0x8024_4022));
        assert!(!is_retried(PlatformError::CANCELLED));
        assert_eq!(backoff(1), Duration::from_secs(2));
        assert_eq!(backoff(2), Duration::from_secs(6));
        assert_eq!(backoff(3), Duration::from_secs(18));
        // Bounded however many attempts a caller allows.
        assert_eq!(backoff(100), backoff(6));
    }

    #[test]
    fn result_codes_map_to_errors() {
        assert!(check_result_code(orcSucceeded).is_ok());
        assert!(check_result_code(orcSucceededWithErrors).is_ok());
        assert_eq!(check_result_code(orcAborted).unwrap_err().code, E_ABORT);
        assert_eq!(
            check_result_code(OperationResultCode(4)).unwrap_err().code,
            E_FAIL
        );
    }

    #[test]
    fn servers_map_to_the_documented_selection() {
        assert_eq!(server_selection(WuaServer::WindowsUpdate).0, 2);
        assert_eq!(server_selection(WuaServer::Default).0, 0);
    }

    #[test]
    fn attempts_are_at_least_one() {
        assert_eq!(WindowsUpdateSearcher::with_max_attempts(0).max_attempts, 1);
        assert_eq!(WindowsUpdateSearcher::new().max_attempts, 3);
    }
}
