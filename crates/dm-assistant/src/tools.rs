//! The assistant's client tools: read-only views of this PC's state through the [`World`]
//! trait (the app implements it), and `suggest_plan`, which only shows the user a button.
//!
//! Privacy (D45): nothing sent to the API carries a device instance ID (it can contain a
//! serial number), the Windows user name, the computer name or the user-profile path.
//! Devices and candidates appear as short references (`d1`, `c1`) that only the backend
//! maps back to IDs; every string of a tool result is scrubbed before it leaves
//! ([`Scrubber`]), and long strings are cut.

use async_trait::async_trait;
use dm_core::{
    assistant::{AssistantEvent, AssistantSuggestion, SuggestionKind},
    candidate::{DriverCandidate, InstallMethod},
    device::{Device, DeviceStatus},
    error::AppError,
    history::{HistoryEntry, RollbackAvailability},
    ids::{CandidateId, DeviceId},
    ipc::{DeviceDetail, DeviceView, InventorySnapshot, LogRecord},
    job::{ItemOutcome, LogLevel},
    plan::DriverSnapshot,
    search::CheckState,
};
use dm_core::{t, ts};
use serde_json::{Map, Value, json};

/// Rows `list_devices` returns at most.
pub const MAX_DEVICE_ROWS: usize = 120;
/// Candidates `get_device_details` returns at most.
const MAX_CANDIDATES: usize = 25;
/// History entries per device in `get_device_details`.
const MAX_DEVICE_HISTORY: usize = 10;
/// Default and highest `limit` of `get_history` and `get_recent_log`.
const DEFAULT_LIMIT: u64 = 20;
const MAX_LIMIT: u64 = 50;
/// Candidates one suggestion may name.
const MAX_SUGGESTED: usize = 20;
/// Longest `reason` of a suggestion, in characters.
pub const MAX_REASON_CHARS: usize = 200;
/// Longest `query` of `list_devices`, in characters.
const MAX_QUERY_CHARS: usize = 100;
/// Most characters of one string in a tool result.
const MAX_FIELD_CHARS: usize = 300;
/// Log records read before the level filter.
const LOG_SCAN: u32 = 2_000;

/// Whether a search ran, as the app tracks it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SearchStatus {
    /// RFC 3339 UTC time the last search finished, if one did since the app started.
    pub last_finished_at: Option<String>,
    pub running: bool,
}

/// Strings that identify the user or the PC and never go to the API.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PrivateStrings {
    pub user_name: Option<String>,
    pub computer_name: Option<String>,
    /// The user-profile folder, for example `C:\Users\name`.
    pub profile_dir: Option<String>,
}

/// What the tools may read. The app implements it over its backend state; every method is
/// read-only.
#[async_trait]
pub trait World: Send + Sync {
    /// The stored scan with the latest search results, as the device list shows it.
    /// `None` before the first scan.
    fn snapshot(&self) -> Option<InventorySnapshot>;
    fn search_status(&self) -> SearchStatus;
    /// One device with its candidates, links and history entries.
    async fn device_detail(&self, id: &DeviceId) -> Result<DeviceDetail, AppError>;
    /// The newest `limit` history entries, newest first.
    async fn history(&self, limit: u32) -> Result<Vec<HistoryEntry>, AppError>;
    /// The newest `limit` app and helper log records, oldest first.
    async fn log(&self, limit: u32) -> Result<Vec<LogRecord>, AppError>;
    /// A candidate of the latest search for the stored scan.
    fn candidate(&self, id: &CandidateId) -> Option<DriverCandidate>;
    fn private_strings(&self) -> PrivateStrings;
}

/// The short references of one conversation: `d<n>` for devices, `c<n>` for candidates.
/// Stable within the conversation; only the backend maps them back.
#[derive(Debug, Clone, Default)]
pub struct Refs {
    devices: Vec<DeviceId>,
    candidates: Vec<CandidateId>,
}

fn same_device(a: &DeviceId, b: &DeviceId) -> bool {
    a.0.eq_ignore_ascii_case(&b.0)
}

impl Refs {
    pub fn device(&mut self, id: &DeviceId) -> String {
        let n = match self.devices.iter().position(|d| same_device(d, id)) {
            Some(i) => i,
            None => {
                self.devices.push(id.clone());
                self.devices.len() - 1
            }
        };
        format!("d{}", n + 1)
    }

    pub fn candidate(&mut self, id: &CandidateId) -> String {
        let n = match self.candidates.iter().position(|c| c == id) {
            Some(i) => i,
            None => {
                self.candidates.push(id.clone());
                self.candidates.len() - 1
            }
        };
        format!("c{}", n + 1)
    }

    fn index(reference: &str, prefix: char) -> Option<usize> {
        let digits = reference.trim().strip_prefix(prefix)?;
        if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        digits.parse::<usize>().ok()?.checked_sub(1)
    }

    pub fn device_id(&self, reference: &str) -> Option<&DeviceId> {
        self.devices.get(Self::index(reference, 'd')?)
    }

    pub fn candidate_id(&self, reference: &str) -> Option<&CandidateId> {
        self.candidates.get(Self::index(reference, 'c')?)
    }
}

/// Replaces private strings in text that goes to the API. Matching ignores ASCII case;
/// names match only as whole words.
#[derive(Debug, Default)]
pub struct Scrubber {
    rules: Vec<(String, String, bool)>,
}

impl Scrubber {
    /// Device instance IDs of `snapshot` become their references; then the profile
    /// folder, the computer name and the user name are replaced.
    pub fn new(
        private: &PrivateStrings,
        snapshot: Option<&InventorySnapshot>,
        refs: &mut Refs,
    ) -> Self {
        let mut rules = Vec::new();
        if let Some(s) = snapshot {
            // References follow the device list's order the first time they are given.
            for v in &s.devices {
                refs.device(&v.device.id);
            }
            let mut ids: Vec<&DeviceId> = s.devices.iter().map(|v| &v.device.id).collect();
            // Longer IDs first, so a parent's ID never cuts into a child's.
            ids.sort_by_key(|id| std::cmp::Reverse(id.0.len()));
            for id in ids {
                if id.0.len() >= 4 {
                    rules.push((
                        id.0.to_ascii_uppercase(),
                        format!("device {}", refs.device(id)),
                        false,
                    ));
                }
            }
        }
        if let Some(dir) = private
            .profile_dir
            .as_deref()
            .map(str::trim)
            .filter(|d| d.len() >= 4)
        {
            rules.push((
                dir.trim_end_matches('\\').to_ascii_uppercase(),
                "%USERPROFILE%".into(),
                false,
            ));
        }
        if let Some(name) = private
            .computer_name
            .as_deref()
            .map(str::trim)
            .filter(|n| n.chars().count() >= 3)
        {
            rules.push((name.to_ascii_uppercase(), "<computer>".into(), true));
        }
        if let Some(name) = private
            .user_name
            .as_deref()
            .map(str::trim)
            .filter(|n| n.chars().count() >= 3)
        {
            rules.push((name.to_ascii_uppercase(), "<user>".into(), true));
        }
        Self { rules }
    }

    pub fn text(&self, s: &str) -> String {
        let mut out = s.to_owned();
        for (needle, replacement, whole_word) in &self.rules {
            out = replace_ci(&out, needle, replacement, *whole_word);
        }
        out
    }

    /// Scrubs every string in `value`, keys included, and cuts long ones.
    pub fn value(&self, value: &mut Value) {
        match value {
            Value::String(s) => *s = clip(&self.text(s), MAX_FIELD_CHARS),
            Value::Array(items) => items.iter_mut().for_each(|v| self.value(v)),
            Value::Object(map) => {
                let old = std::mem::take(map);
                for (k, mut v) in old {
                    self.value(&mut v);
                    map.insert(self.text(&k), v);
                }
            }
            _ => {}
        }
    }
}

/// `needle` is ASCII-uppercased; `haystack` is matched ignoring ASCII case. ASCII case
/// mapping keeps byte offsets, so positions in the uppercased copy are positions in the
/// original.
fn replace_ci(haystack: &str, needle: &str, replacement: &str, whole_word: bool) -> String {
    if needle.is_empty() {
        return haystack.to_owned();
    }
    let upper = haystack.to_ascii_uppercase();
    let is_word = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
    let mut out = String::with_capacity(haystack.len());
    let mut last = 0;
    let mut from = 0;
    while let Some(found) = upper[from..].find(needle) {
        let start = from + found;
        let end = start + needle.len();
        let ok = !whole_word
            || (!is_word(haystack[..start].chars().next_back())
                && !is_word(haystack[end..].chars().next()));
        if ok {
            out.push_str(&haystack[last..start]);
            out.push_str(replacement);
            last = end;
            from = end;
        } else {
            from = start + haystack[start..].chars().next().map_or(1, char::len_utf8);
        }
        if from >= haystack.len() {
            break;
        }
    }
    out.push_str(&haystack[last..]);
    out
}

/// At most `max` characters; a cut string ends with an ellipsis.
pub fn clip(s: &str, max: usize) -> String {
    match s.char_indices().nth(max) {
        Some((end, _)) => format!("{}…", &s[..end]),
        None => s.to_owned(),
    }
}

/// An enum's wire name (camelCase or kebab-case, as `dm-core` serializes it).
fn tag<T: serde::Serialize>(value: &T) -> Value {
    serde_json::to_value(value).unwrap_or(Value::Null)
}

/// The tool definitions as sent. Each description says when to call the tool. Strict
/// schemas: `additionalProperties: false` and `required`; numeric and length limits are
/// stated in the descriptions and checked in code.
pub fn client_tools() -> Vec<Value> {
    let tool = |name: &str, description: &str, properties: Value, required: &[&str]| {
        json!({
            "name": name,
            "description": description,
            "input_schema": {
                "type": "object",
                "properties": properties,
                "additionalProperties": false,
                "required": required,
            },
            "strict": true,
        })
    };
    vec![
        tool(
            "get_system_summary",
            "Read this PC's identity and state: maker, model, form factor, Windows edition, build and architecture, whether memory integrity runs, the driver update policies (organization management, WSUS), device counts, and whether and when a driver search ran. Call it first when a question depends on the PC as a whole, or when you need to know whether a search has run.",
            json!({}),
            &[],
        ),
        tool(
            "list_devices",
            "List this PC's devices as compact rows with a short reference (d1, d2, ...), name, class, status, Device Manager problem code, the installed driver's provider, version and date, and a one-word update state. Call it to find devices with problems (filter \"problems\"), devices with available driver updates (\"updates\"), or any device (\"all\"), optionally narrowed by `query`, a case-insensitive text matched against name, class, maker and driver provider (at most 100 characters). Use the references with get_device_details.",
            json!({
                "filter": {"type": "string", "enum": ["problems", "updates", "all"], "description": "Which devices to list."},
                "query": {"type": "string", "description": "Optional text to narrow the list, at most 100 characters."}
            }),
            &["filter"],
        ),
        tool(
            "get_device_details",
            "Read everything the app knows about one device: hardware and compatible IDs, status and problem code with its meaning, the installed driver (provider, version, date, INF, signature), the candidate drivers of the latest search with references (c1, c2, ...), their source, trust tier, version, date, verdict, whether it was checked on this PC, reasons, risks, install method and whether they can be installed or checked, the maker's official pages, and this device's install history. Call it before you explain a device's driver situation or suggest a plan for it.",
            json!({
                "device": {"type": "string", "description": "A device reference from list_devices, such as \"d7\"."}
            }),
            &["device"],
        ),
        tool(
            "get_history",
            "Read the app's recent driver install, rollback and backup history, newest first. Call it when the user asks what the app changed, or about a problem that started after an install.",
            json!({
                "limit": {"type": "integer", "description": "How many entries, 1 to 50; default 20."}
            }),
            &[],
        ),
        tool(
            "get_recent_log",
            "Read the newest records of the app's and its elevated helper's logs at or above a level. Call it when the user reports an error, a failed search, download or install, and you need the technical cause.",
            json!({
                "level": {"type": "string", "enum": ["error", "warn", "info"], "description": "The lowest level to include."},
                "limit": {"type": "integer", "description": "How many records, 1 to 50; default 20."}
            }),
            &["level"],
        ),
        tool(
            "suggest_plan",
            "Show the user a button that opens the app's own plan and confirmation for the given candidates: \"install\" plans an install, \"check\" plans a dry run that downloads, verifies and lets Windows rank the drivers without installing anything. Call it only after get_device_details, only for candidates the details mark as installable (install) or installable or checkable (check), at most one candidate per device, when you recommend that action. It installs nothing: the user reviews the plan and decides. `reason` is one short sentence in the user's language, at most 200 characters.",
            json!({
                "kind": {"type": "string", "enum": ["install", "check"]},
                "candidates": {"type": "array", "items": {"type": "string"}, "description": "Candidate references such as \"c3\"."},
                "reason": {"type": "string", "description": "Why, in one short sentence, at most 200 characters."}
            }),
            &["kind", "candidates", "reason"],
        ),
    ]
}

/// What one tool call produced.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolOutcome {
    /// The `tool_result` content, already scrubbed.
    pub content: String,
    pub is_error: bool,
}

/// Reads an object input with exactly the allowed keys.
fn object<'a>(
    input: &'a Value,
    allowed: &[&str],
    required: &[&str],
) -> Result<&'a Map<String, Value>, String> {
    let Value::Object(map) = input else {
        return Err("The input must be a JSON object.".into());
    };
    if let Some(extra) = map.keys().find(|k| !allowed.contains(&k.as_str())) {
        return Err(format!("Unknown input field `{extra}`."));
    }
    if let Some(missing) = required.iter().find(|r| !map.contains_key(**r)) {
        return Err(format!("The input field `{missing}` is required."));
    }
    Ok(map)
}

fn string_in<'a>(
    map: &'a Map<String, Value>,
    key: &str,
    allowed: &[&str],
) -> Result<&'a str, String> {
    match map.get(key) {
        Some(Value::String(s)) if allowed.contains(&s.as_str()) => Ok(s),
        _ => Err(format!("`{key}` must be one of: {}.", allowed.join(", "))),
    }
}

fn limit(map: &Map<String, Value>) -> Result<u32, String> {
    match map.get("limit") {
        None | Some(Value::Null) => Ok(DEFAULT_LIMIT as u32),
        Some(v) => match v.as_u64() {
            Some(n) if (1..=MAX_LIMIT).contains(&n) => Ok(n as u32),
            _ => Err("`limit` must be a whole number from 1 to 50.".into()),
        },
    }
}

fn problem_meaning(code: u32) -> &'static str {
    match code {
        1 => "The device is not configured correctly (no driver installed).",
        3 => "The driver may be corrupted, or the system is low on memory.",
        10 => "The device cannot start; the driver failed to start it.",
        12 => "The device cannot find enough free resources.",
        14 => "The device needs a restart to work.",
        18 => "The drivers for this device need to be reinstalled.",
        19 => {
            "Windows cannot start the device: its registry configuration is incomplete or damaged."
        }
        21 => "Windows is removing the device.",
        22 => "The device is disabled.",
        24 => "The device is not present, not working properly, or does not have all its drivers.",
        28 => "The drivers for this device are not installed.",
        29 => "The device is disabled because its firmware did not give it the required resources.",
        31 => "Windows cannot load the drivers this device needs.",
        32 => "The driver's service is disabled.",
        33 => "Windows cannot determine which resources the device needs.",
        34 => "Windows cannot determine the device's settings.",
        35 => "The firmware lacks information to configure the device.",
        37 => "Windows cannot initialize the device driver.",
        38 => "Windows cannot load the driver because a previous instance is still in memory.",
        39 => "Windows cannot load the driver; it may be corrupted or missing.",
        40 => "Windows cannot access the device: its service key information is missing or wrong.",
        41 => "Windows loaded the driver but cannot find the device.",
        43 => "Windows stopped the device because it reported problems.",
        45 => "The device is not connected.",
        47 => "The device was prepared for safe removal and needs to be reconnected.",
        48 => "The driver was blocked from starting because it has known problems with Windows.",
        49 => "Windows cannot start new devices because the system registry is too large.",
        52 => "Windows cannot verify the digital signature of the driver.",
        _ => "See Device Manager for this problem code.",
    }
}

/// One word for the update state the device list shows.
fn update_word(view: &DeviceView) -> &'static str {
    match view.status {
        DeviceStatus::UpdateAvailable => "available",
        DeviceStatus::UpToDate => "upToDate",
        DeviceStatus::MissingDriver => "missing",
        DeviceStatus::NoDriverNeeded => "notNeeded",
        DeviceStatus::Unknown => match view.check {
            CheckState::NotSearched => "notSearched",
            CheckState::NotCheckedYet => "notCheckedYet",
            CheckState::LeftOut => "leftOut",
            CheckState::Partial | CheckState::CatalogPending => "incomplete",
            CheckState::Complete => "unconfirmed",
        },
    }
}

fn is_problem(view: &DeviceView) -> bool {
    view.device.state.problem.is_some()
        || view.status == DeviceStatus::MissingDriver
        || !view.driver_warnings.is_empty()
}

fn driver_short(device: &Device) -> Value {
    match &device.driver {
        Some(d) => json!({
            "provider": d.provider,
            "version": d.version.map(|v| v.to_string()),
            "date": d.date.map(|v| v.to_string()),
        }),
        None => Value::Null,
    }
}

fn snapshot_json(s: Option<&DriverSnapshot>) -> Value {
    match s {
        Some(s) => json!({
            "provider": s.provider,
            "version": s.version.map(|v| v.to_string()),
            "date": s.date.map(|v| v.to_string()),
            "inf": s.inf_name,
            "signature": tag(&s.signature),
        }),
        None => Value::Null,
    }
}

fn outcome_json(o: &ItemOutcome) -> Value {
    let (kind, message) = match o {
        ItemOutcome::Installed(_) => ("installed", None),
        ItemOutcome::RolledBack(_) => ("rolledBack", None),
        ItemOutcome::WouldInstall(_) => ("dryRunPassed", None),
        ItemOutcome::Blocked(e) => ("blocked", Some(e.message.clone())),
        ItemOutcome::Failed(e) => ("failed", Some(e.message.clone())),
        ItemOutcome::Skipped(why) => ("skipped", Some(why.clone())),
        ItemOutcome::Cancelled => ("cancelled", None),
    };
    json!({"result": kind, "message": message})
}

fn history_json(e: &HistoryEntry, refs: &mut Refs, snapshot: Option<&InventorySnapshot>) -> Value {
    let known = snapshot.is_some_and(|s| {
        s.devices
            .iter()
            .any(|v| same_device(&v.device.id, &e.device_id))
    });
    json!({
        "at": e.at,
        "action": tag(&e.action),
        "device": if known { Value::String(refs.device(&e.device_id)) } else { Value::Null },
        "deviceName": e.device_name,
        "source": e.source.map(|s| tag(&s)),
        "from": snapshot_json(e.from.as_ref()),
        "to": snapshot_json(e.to.as_ref()),
        "outcome": outcome_json(&e.outcome),
        "rollbackAvailable": matches!(e.rollback, RollbackAvailability::Available),
        "rollbackUnavailableBecause": match &e.rollback {
            RollbackAvailability::Unavailable { reason } => Some(reason.clone()),
            RollbackAvailability::Available => None,
        },
        "restorePointCreated": e.restore_point_sequence.is_some(),
        "packageAddedByThisApp": e.package_added_by_job,
    })
}

/// How sure the candidate's verdict is.
fn certainty(c: &DriverCandidate) -> &'static str {
    if c.checked_at.is_some() {
        "checkedOnThisPc"
    } else if c.source == dm_core::ids::SourceId::DriverStore && c.estimated_rank.is_some() {
        "rankedByWindows"
    } else {
        "estimate"
    }
}

fn candidate_json(c: &DriverCandidate, refs: &mut Refs) -> Value {
    json!({
        "ref": refs.candidate(&c.id),
        "source": tag(&c.source),
        "trust": tag(&c.trust),
        "title": c.title,
        "provider": c.provider,
        "version": c.version.map(|v| v.to_string()),
        "date": c.date.map(|v| v.to_string()),
        "verdict": tag(&c.verdict),
        "certainty": certainty(c),
        "checkedAt": c.checked_at,
        "notApplicableBecause": c.not_applicable.map(|r| tag(&r)),
        "optionalUpdate": c.optional,
        "hiddenByDefault": c.hidden_by_default,
        "reasons": c.reasons.iter().map(|r| clip(&r.text, 200)).collect::<Vec<_>>(),
        "risks": c.risks.iter().map(tag).collect::<Vec<_>>(),
        "installMethod": tag(&c.install_method),
        "signature": tag(&c.signature),
        "installable": c.is_installable(),
        "checkable": c.is_checkable(),
        "dataAsOf": c.data_as_of,
    })
}

/// Runs one tool call. Emits `ToolUsed` (and `Suggestion` for an accepted `suggest_plan`).
pub async fn run_tool(
    world: &dyn World,
    refs: &mut Refs,
    name: &str,
    input: &Value,
    emit: &mut (dyn FnMut(AssistantEvent) + Send),
) -> ToolOutcome {
    let snapshot = world.snapshot();
    let scrubber = Scrubber::new(&world.private_strings(), snapshot.as_ref(), refs);
    let result = match name {
        "get_system_summary" => system_summary(world, snapshot.as_ref(), input, emit),
        "list_devices" => list_devices(snapshot.as_ref(), refs, input, emit),
        "get_device_details" => device_details(world, snapshot.as_ref(), refs, input, emit).await,
        "get_history" => history(world, snapshot.as_ref(), refs, input, emit).await,
        "get_recent_log" => recent_log(world, snapshot.as_ref(), refs, input, emit).await,
        "suggest_plan" => suggest_plan(world, snapshot.as_ref(), refs, input, emit),
        other => Err(format!("There is no tool named `{other}`.")),
    };
    match result {
        Ok(mut value) => {
            scrubber.value(&mut value);
            let content = match value {
                Value::String(s) => s,
                other => other.to_string(),
            };
            ToolOutcome {
                content,
                is_error: false,
            }
        }
        Err(message) => ToolOutcome {
            content: scrubber.text(&message),
            is_error: true,
        },
    }
}

fn used(emit: &mut (dyn FnMut(AssistantEvent) + Send), tool: &str, detail: String) {
    emit(AssistantEvent::ToolUsed {
        tool: tool.to_owned(),
        detail,
    });
}

fn system_summary(
    world: &dyn World,
    snapshot: Option<&InventorySnapshot>,
    input: &Value,
    emit: &mut (dyn FnMut(AssistantEvent) + Send),
) -> Result<Value, String> {
    used(
        emit,
        "get_system_summary",
        ts!(tr: "Sistem özeti okundu", en: "Read the system summary").into(),
    );
    object(input, &[], &[])?;
    let search = world.search_status();
    let Some(s) = snapshot else {
        return Ok(json!({
            "scanned": false,
            "note": "The app has not scanned this PC's devices yet. The user can press Scan or wait for the first scan.",
            "search": {"hasRun": false, "runningNow": search.running},
        }));
    };
    let sys = &s.system;
    let devices = &s.devices;
    let searched = devices
        .iter()
        .filter(|v| v.check != CheckState::NotSearched)
        .count();
    let mode = if sys.managed {
        "reportOnly: the organization manages driver updates on this PC"
    } else if sys.read_only {
        "reportOnly: this Windows is not x64"
    } else {
        "full"
    };
    Ok(json!({
        "scanned": true,
        "scannedAt": s.taken_at,
        "computer": {
            "maker": sys.manufacturer,
            "model": sys.product_version.as_ref().or(sys.product_name.as_ref()),
            "productName": sys.product_name,
            "family": sys.family,
            "formFactor": tag(&sys.form_factor),
            "biosVersion": sys.bios_version,
            "biosDate": sys.bios_release_date,
        },
        "windows": {
            "edition": sys.os.product_name,
            "displayVersion": sys.os.display_version,
            "build": format!("{}.{}", sys.os.build, sys.os.ubr),
            "architecture": tag(&sys.os.native_arch),
            "has2026DriverPolicy": sys.os.has_2026_driver_policy(),
        },
        "memoryIntegrity": tag(&sys.memory_integrity),
        "updatePolicy": {
            "managedByOrganization": sys.managed,
            "windowsUpdateDriversExcluded": sys.policy.exclude_wu_drivers,
            "wsusConfigured": sys.policy.wsus_server.is_some(),
            "driversFromWsus": sys.policy.drivers_from_wsus,
            "noInternetWindowsUpdate": sys.policy.no_internet_wu,
            "deviceInstallRestricted": sys.policy.device_install_restricted,
            "attestationSignedAllowed": sys.policy.allow_attestation_signed,
            "driverSearchOrderPolicy": sys.policy.search_order_config,
        },
        "appMode": mode,
        "devices": {
            "total": devices.len(),
            "withProblems": devices.iter().filter(|v| is_problem(v)).count(),
            "updatesAvailable": devices.iter().filter(|v| v.status == DeviceStatus::UpdateAvailable).count(),
            "missingDrivers": devices.iter().filter(|v| v.status == DeviceStatus::MissingDriver).count(),
        },
        "search": {
            "hasRun": search.last_finished_at.is_some() || searched > 0,
            "lastFinishedAt": search.last_finished_at,
            "runningNow": search.running,
            "devicesChecked": searched,
        },
    }))
}

fn list_devices(
    snapshot: Option<&InventorySnapshot>,
    refs: &mut Refs,
    input: &Value,
    emit: &mut (dyn FnMut(AssistantEvent) + Send),
) -> Result<Value, String> {
    let map = object(input, &["filter", "query"], &["filter"]);
    let filter = map
        .as_ref()
        .ok()
        .and_then(|m| string_in(m, "filter", &["problems", "updates", "all"]).ok());
    let label = match filter {
        Some("problems") => ts!(tr: "sorunlu olanlar", en: "those with problems"),
        Some("updates") => ts!(tr: "güncellemesi olanlar", en: "those with updates"),
        _ => ts!(tr: "tümü", en: "all"),
    };
    used(
        emit,
        "list_devices",
        t!(tr: "Cihaz listesi okundu ({label})", en: "Read the device list ({label})"),
    );
    let map = map?;
    let filter = string_in(map, "filter", &["problems", "updates", "all"])?;
    let query = match map.get("query") {
        None | Some(Value::Null) => None,
        Some(Value::String(q)) if q.chars().count() <= MAX_QUERY_CHARS => {
            Some(q.trim().to_lowercase()).filter(|q| !q.is_empty())
        }
        Some(_) => return Err("`query` must be text of at most 100 characters.".into()),
    };
    let Some(s) = snapshot else {
        return Ok(json!({"scanned": false, "note": "No device scan yet."}));
    };
    let matching: Vec<&DeviceView> = s
        .devices
        .iter()
        .filter(|v| match filter {
            "problems" => is_problem(v),
            "updates" => v.status == DeviceStatus::UpdateAvailable,
            _ => true,
        })
        .filter(|v| {
            query.as_ref().is_none_or(|q| {
                let d = &v.device;
                [
                    Some(d.name.as_str()),
                    d.class_name.as_deref(),
                    d.class_description.as_deref(),
                    d.manufacturer.as_deref(),
                    d.driver.as_ref().and_then(|x| x.provider.as_deref()),
                ]
                .into_iter()
                .flatten()
                .any(|f| f.to_lowercase().contains(q.as_str()))
            })
        })
        .collect();
    let rows: Vec<Value> = matching
        .iter()
        .take(MAX_DEVICE_ROWS)
        .map(|v| {
            let d = &v.device;
            let mut row = json!({
                "ref": refs.device(&d.id),
                "name": d.name,
                "class": d.class_description.as_ref().or(d.class_name.as_ref()),
                "status": tag(&v.status),
                "problemCode": d.state.problem.map(|p| p.0),
                "driver": driver_short(d),
                "update": update_word(v),
            });
            if !d.state.present {
                row["notConnected"] = json!(true);
            }
            if !v.driver_warnings.is_empty() {
                row["driverWarnings"] =
                    json!(v.driver_warnings.iter().map(tag).collect::<Vec<_>>());
            }
            row
        })
        .collect();
    Ok(json!({
        "filter": filter,
        "total": matching.len(),
        "shown": rows.len(),
        "capped": matching.len() > MAX_DEVICE_ROWS,
        "devices": rows,
    }))
}

async fn device_details(
    world: &dyn World,
    snapshot: Option<&InventorySnapshot>,
    refs: &mut Refs,
    input: &Value,
    emit: &mut (dyn FnMut(AssistantEvent) + Send),
) -> Result<Value, String> {
    let resolved = object(input, &["device"], &["device"]).and_then(|m| match m.get("device") {
        Some(Value::String(r)) => refs.device_id(r).cloned().ok_or_else(|| {
            format!(
                "`{}` is not a device reference from list_devices.",
                clip(r, 20)
            )
        }),
        _ => Err("`device` must be a device reference such as \"d7\".".into()),
    });
    let name = resolved.as_ref().ok().and_then(|id| {
        snapshot.and_then(|s| {
            s.devices
                .iter()
                .find(|v| same_device(&v.device.id, id))
                .map(|v| v.device.name.clone())
        })
    });
    used(
        emit,
        "get_device_details",
        match &name {
            Some(n) => {
                let name = clip(n, 80);
                t!(tr: "Cihaz ayrıntıları okundu: {name}", en: "Read device details: {name}")
            }
            None => {
                ts!(tr: "Cihaz ayrıntıları okunmak istendi", en: "Asked to read device details")
                    .into()
            }
        },
    );
    let id = resolved?;
    if name.is_none() {
        return Err(
            "That device is not in the current scan any more. List the devices again.".into(),
        );
    }
    let detail = world
        .device_detail(&id)
        .await
        .map_err(|e| format!("The device details could not be read: {}", e.message))?;
    let d = &detail.view.device;
    let mut candidates: Vec<&DriverCandidate> = detail.candidates.iter().collect();
    // Listed ones first, then the all-candidates view.
    candidates.sort_by_key(|c| c.hidden_by_default);
    let total_candidates = candidates.len();
    let candidates: Vec<Value> = candidates
        .into_iter()
        .take(MAX_CANDIDATES)
        .map(|c| candidate_json(c, refs))
        .collect();
    let history: Vec<Value> = detail
        .history
        .iter()
        .take(MAX_DEVICE_HISTORY)
        .map(|e| history_json(e, refs, snapshot))
        .collect();
    let driver = d.driver.as_ref().map(|x| {
        json!({
            "provider": x.provider,
            "version": x.version.map(|v| v.to_string()),
            "date": x.date.map(|v| v.to_string()),
            "inf": x.inf_name,
            "description": x.description,
            "signature": x.signature.as_ref().map(|s| tag(&s.kind)),
            "signer": x.signature.as_ref().and_then(|s| s.signer.clone()),
            "shipsWithWindows": x.inbox.map(|k| tag(&k)),
        })
    });
    let best = detail
        .view
        .best_candidate
        .as_ref()
        .map(|c| refs.candidate(c));
    Ok(json!({
        "ref": refs.device(&d.id),
        "name": d.name,
        "class": d.class_description.as_ref().or(d.class_name.as_ref()),
        "category": tag(&d.category),
        "bootCritical": d.category.is_boot_critical(),
        "manufacturer": d.manufacturer,
        "hardwareIds": d.hardware_ids.iter().take(6).collect::<Vec<_>>(),
        "compatibleIds": d.compatible_ids.iter().take(4).collect::<Vec<_>>(),
        "connected": d.state.present,
        "started": d.state.started,
        "disabled": d.state.disabled,
        "problem": d.state.problem.map(|p| json!({"code": p.0, "meaning": problem_meaning(p.0)})),
        "status": tag(&detail.view.status),
        "searchCoverage": tag(&detail.view.check),
        "noDriverReason": detail.view.no_driver_reason.map(|r| tag(&r)),
        "installedDriver": driver,
        "installedDriverWarnings": detail.view.driver_warnings.iter().map(tag).collect::<Vec<_>>(),
        "changedByWindowsSinceAppInstall": detail.view.changed_since_install.is_some(),
        "bestCandidate": best,
        "candidates": candidates,
        "candidatesTotal": total_candidates,
        "makerPages": detail.view.links.iter().map(|l| json!({"title": l.label, "url": l.url})).collect::<Vec<_>>(),
        "history": history,
    }))
}

async fn history(
    world: &dyn World,
    snapshot: Option<&InventorySnapshot>,
    refs: &mut Refs,
    input: &Value,
    emit: &mut (dyn FnMut(AssistantEvent) + Send),
) -> Result<Value, String> {
    used(
        emit,
        "get_history",
        ts!(tr: "Kurulum geçmişi okundu", en: "Read the install history").into(),
    );
    let map = object(input, &["limit"], &[])?;
    let limit = limit(map)?;
    let entries = world
        .history(limit)
        .await
        .map_err(|e| format!("The history could not be read: {}", e.message))?;
    let rows: Vec<Value> = entries
        .iter()
        .take(limit as usize)
        .map(|e| history_json(e, refs, snapshot))
        .collect();
    Ok(json!({"entries": rows, "count": rows.len()}))
}

async fn recent_log(
    world: &dyn World,
    snapshot: Option<&InventorySnapshot>,
    refs: &mut Refs,
    input: &Value,
    emit: &mut (dyn FnMut(AssistantEvent) + Send),
) -> Result<Value, String> {
    let map = object(input, &["level", "limit"], &["level"]);
    let level = map
        .as_ref()
        .ok()
        .and_then(|m| string_in(m, "level", &["error", "warn", "info"]).ok());
    let label = match level {
        Some("error") => ts!(tr: " (hatalar)", en: " (errors)"),
        Some("warn") => ts!(tr: " (uyarılar ve hatalar)", en: " (warnings and errors)"),
        Some(_) => ts!(tr: " (tümü)", en: " (all)"),
        None => "",
    };
    used(
        emit,
        "get_recent_log",
        t!(tr: "Son günlük kayıtları okundu{label}", en: "Read the recent log records{label}"),
    );
    let map = map?;
    let level = string_in(map, "level", &["error", "warn", "info"])?;
    let limit = limit(map)? as usize;
    let rank = |l: LogLevel| match l {
        LogLevel::Info => 0,
        LogLevel::Warn => 1,
        LogLevel::Error => 2,
    };
    let min = match level {
        "error" => 2,
        "warn" => 1,
        _ => 0,
    };
    let records = world
        .log(LOG_SCAN)
        .await
        .map_err(|e| format!("The logs could not be read: {}", e.message))?;
    let mut picked: Vec<&LogRecord> = records
        .iter()
        .rev()
        .filter(|r| rank(r.level) >= min)
        .take(limit)
        .collect();
    picked.reverse();
    let known = |id: &DeviceId| {
        snapshot.is_some_and(|s| s.devices.iter().any(|v| same_device(&v.device.id, id)))
    };
    let rows: Vec<Value> = picked
        .into_iter()
        .map(|r| {
            json!({
                "at": r.at,
                "level": tag(&r.level),
                "message": r.message,
                "device": r.device_id.as_ref().filter(|id| known(id)).map(|id| refs.device(id)),
            })
        })
        .collect();
    Ok(json!({"level": level, "records": rows, "count": rows.len()}))
}

fn suggest_plan(
    world: &dyn World,
    snapshot: Option<&InventorySnapshot>,
    refs: &mut Refs,
    input: &Value,
    emit: &mut (dyn FnMut(AssistantEvent) + Send),
) -> Result<Value, String> {
    let map = object(
        input,
        &["kind", "candidates", "reason"],
        &["kind", "candidates", "reason"],
    );
    let kind = map
        .as_ref()
        .ok()
        .and_then(|m| string_in(m, "kind", &["install", "check"]).ok());
    used(
        emit,
        "suggest_plan",
        if kind == Some("check") {
            ts!(tr: "Denetim önerisi hazırlandı", en: "Prepared a check suggestion").into()
        } else {
            ts!(tr: "Kurulum önerisi hazırlandı", en: "Prepared an install suggestion").into()
        },
    );
    let map = map?;
    let kind = match string_in(map, "kind", &["install", "check"])? {
        "check" => SuggestionKind::Check,
        _ => SuggestionKind::Install,
    };
    let reason = match map.get("reason") {
        Some(Value::String(r)) if !r.trim().is_empty() && r.chars().count() <= MAX_REASON_CHARS => {
            r.trim().to_owned()
        }
        _ => {
            return Err(
                "`reason` must be one non-empty sentence of at most 200 characters.".into(),
            );
        }
    };
    let wanted: Vec<&str> = match map.get("candidates") {
        Some(Value::Array(items)) if !items.is_empty() && items.len() <= MAX_SUGGESTED => {
            let names: Option<Vec<&str>> = items.iter().map(Value::as_str).collect();
            names.ok_or("`candidates` must be a list of candidate references such as \"c3\".")?
        }
        _ => {
            return Err(
                "`candidates` must list 1 to 20 candidate references such as \"c3\".".into(),
            );
        }
    };
    let Some(s) = snapshot else {
        return Err("No device scan yet, so there is nothing to plan.".into());
    };
    let mut problems = Vec::new();
    let mut accepted: Vec<(CandidateId, DeviceId)> = Vec::new();
    for reference in wanted {
        let shown = clip(reference, 20);
        let Some(id) = refs.candidate_id(reference).cloned() else {
            problems.push(format!(
                "{shown}: not a candidate reference from get_device_details."
            ));
            continue;
        };
        let Some(c) = world.candidate(&id) else {
            problems.push(format!(
                "{shown}: no longer in the latest search results; the user must search again."
            ));
            continue;
        };
        if accepted.iter().any(|(cid, _)| *cid == id) {
            continue;
        }
        let eligible = match kind {
            SuggestionKind::Install => c.is_installable(),
            SuggestionKind::Check => c.is_installable() || c.is_checkable(),
        };
        let verdict = tag(&c.verdict);
        if !eligible {
            problems.push(match (kind, c.install_method) {
                (_, InstallMethod::WindowsUpdateOnly) => {
                    format!("{shown}: only Windows Update can install it (Settings > Windows Update).")
                }
                (SuggestionKind::Install, _) => format!(
                    "{shown}: not installable (verdict {verdict}); a to-be-confirmed candidate needs a \"check\" first if it is checkable."
                ),
                (SuggestionKind::Check, _) => format!("{shown}: cannot be checked (verdict {verdict})."),
            });
            continue;
        }
        if matches!(
            c.install_method,
            InstallMethod::ExtractedInf | InstallMethod::VendorInstaller
        ) {
            problems.push(format!("{shown}: this version of the app cannot install drivers that come as a vendor program."));
            continue;
        }
        let present = s
            .devices
            .iter()
            .any(|v| same_device(&v.device.id, &c.device_id) && v.device.state.present);
        if !present {
            problems.push(format!("{shown}: its device is not connected now."));
            continue;
        }
        if accepted.iter().any(|(_, d)| same_device(d, &c.device_id)) {
            problems.push(format!("{shown}: another suggested candidate is for the same device; choose one driver per device."));
            continue;
        }
        accepted.push((id, c.device_id.clone()));
    }
    if !problems.is_empty() {
        return Err(format!(
            "No button was shown. These candidates are not eligible: {}",
            problems.join(" ")
        ));
    }
    let count = accepted.len();
    emit(AssistantEvent::Suggestion(AssistantSuggestion {
        kind,
        candidate_ids: accepted.into_iter().map(|(c, _)| c).collect(),
        reason,
    }));
    let what = match kind {
        SuggestionKind::Install => "install plan",
        SuggestionKind::Check => "dry-run check plan",
    };
    Ok(Value::String(format!(
        "A button for a {what} of {count} candidate(s) is shown under your reply. Nothing has been installed or changed: the user reviews the app's plan and decides through its own confirmation (and Windows' administrator prompt for an install). Do not say that anything was installed."
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refs_are_stable_and_case_insensitive() {
        let mut refs = Refs::default();
        let a = DeviceId(r"PCI\VEN_1\3&1".into());
        assert_eq!(refs.device(&a), "d1");
        assert_eq!(refs.device(&DeviceId(r"pci\ven_1\3&1".into())), "d1");
        assert_eq!(refs.device(&DeviceId("USB\\X\\2".into())), "d2");
        assert_eq!(refs.device_id("d1"), Some(&a));
        assert_eq!(
            refs.device_id(" d2 ").map(|d| d.0.as_str()),
            Some("USB\\X\\2")
        );
        for bad in ["d0", "d3", "c1", "d", "d1x", "dx", "d-1"] {
            assert_eq!(refs.device_id(bad), None, "{bad}");
        }
        assert_eq!(refs.candidate(&CandidateId("x".into())), "c1");
        assert_eq!(refs.candidate_id("c1").map(|c| c.0.as_str()), Some("x"));
    }

    #[test]
    fn scrubbing_replaces_private_strings_as_whole_words() {
        let private = PrivateStrings {
            user_name: Some("Mustafa".into()),
            computer_name: Some("DESKTOP-AB12".into()),
            profile_dir: Some(r"C:\Users\Mustafa".into()),
        };
        let mut refs = Refs::default();
        let s = Scrubber::new(&private, None, &mut refs);
        assert_eq!(
            s.text(r"Opened c:\users\mustafa\AppData\x.log on desktop-ab12 for MUSTAFA's mouse"),
            r"Opened %USERPROFILE%\AppData\x.log on <computer> for <user>'s mouse"
        );
        // Part of a longer word is left alone.
        assert_eq!(s.text("Mustafakemal"), "Mustafakemal");
        assert_eq!(replace_ci("aaa", "A", "b", false), "bbb");
        assert_eq!(replace_ci("ğüş x ğüş", "X", "y", true), "ğüş y ğüş");
    }

    #[test]
    fn clip_cuts_on_characters() {
        assert_eq!(clip("abc", 3), "abc");
        assert_eq!(clip("çğüşöı", 2), "çğ…");
    }

    #[test]
    fn tool_definitions_are_strict_and_say_when_to_call() {
        let tools = client_tools();
        let names: Vec<&str> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();
        assert_eq!(
            names,
            vec![
                "get_system_summary",
                "list_devices",
                "get_device_details",
                "get_history",
                "get_recent_log",
                "suggest_plan"
            ]
        );
        for t in &tools {
            assert_eq!(t["strict"], true);
            assert_eq!(t["input_schema"]["type"], "object");
            assert_eq!(t["input_schema"]["additionalProperties"], false);
            assert!(t["input_schema"]["required"].is_array());
            assert!(t.get("eager_input_streaming").is_none());
            let d = t["description"].as_str().unwrap();
            assert!(d.contains("Call it"), "{d}");
            let schema = t["input_schema"].to_string();
            for unsupported in ["minimum", "maximum", "maxLength", "minLength", "maxItems"] {
                assert!(!schema.contains(unsupported), "{schema}");
            }
        }
    }
}
