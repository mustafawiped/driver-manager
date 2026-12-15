//! Test fakes: a scripted transport that replays event streams (never the network), and a
//! small PC to read.

use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
};

use async_trait::async_trait;
use dm_core::{
    candidate::{DriverCandidate, InstallMethod, Verdict},
    device::{DevNodeState, Device, DeviceCategory, DeviceStatus, InstalledDriver, ProblemCode},
    error::AppError,
    history::{HistoryAction, HistoryEntry, RollbackAvailability},
    ids::{CandidateId, DeviceId, SourceId},
    ipc::{DeviceDetail, DeviceView, InventorySnapshot, LogRecord},
    job::{ItemOutcome, LogLevel},
    search::CheckState,
    signature::SignatureKind,
    source::TrustTier,
    system::{Arch, FormFactor, MemoryIntegrity, OemVendor, OsInfo, SystemInfo, UpdatePolicy},
    version::DriverDate,
};
use dm_net::{CancelSignal, NetError};
use serde_json::{Value, json};

use crate::{
    key::ApiKey,
    tools::{PrivateStrings, SearchStatus, World},
    transport::{ChunkSource, Reply, ReplyBody, Transport},
};

/// One scripted answer.
pub enum Scripted {
    /// 200 with these stream events.
    Events(Vec<Value>),
    /// A final error answer with this body.
    Status(u16, &'static str),
    /// The request failed before any answer.
    Net(NetError),
    /// 200, these events, then nothing until the request is cancelled.
    Hang(Vec<Value>),
}

#[derive(Default)]
pub struct FakeTransport {
    script: Mutex<VecDeque<Scripted>>,
    /// Every request body sent, parsed.
    pub bodies: Mutex<Vec<Value>>,
    /// The raw bytes of every request body.
    pub raw: Mutex<Vec<String>>,
    /// The key of every request.
    pub keys: Mutex<Vec<String>>,
}

impl FakeTransport {
    pub fn new(script: Vec<Scripted>) -> Arc<Self> {
        Arc::new(Self {
            script: Mutex::new(script.into()),
            ..Self::default()
        })
    }

    pub fn bodies(&self) -> Vec<Value> {
        self.bodies.lock().unwrap().clone()
    }

    pub fn push(&self, more: Scripted) {
        self.script.lock().unwrap().push_back(more);
    }
}

/// The SSE bytes of `events`, as the API frames them.
pub fn sse_bytes(events: &[Value]) -> Vec<u8> {
    let mut out = String::new();
    for e in events {
        let name = e["type"].as_str().unwrap_or("message");
        out.push_str(&format!("event: {name}\r\ndata: {e}\r\n\r\n"));
    }
    out.into_bytes()
}

struct Chunks {
    chunks: VecDeque<Vec<u8>>,
    hang: Option<CancelSignal>,
}

#[async_trait]
impl ChunkSource for Chunks {
    async fn next_chunk(&mut self) -> Result<Option<Vec<u8>>, NetError> {
        if let Some(chunk) = self.chunks.pop_front() {
            return Ok(Some(chunk));
        }
        match &mut self.hang {
            Some(cancel) => {
                while !*cancel.borrow() {
                    if cancel.changed().await.is_err() {
                        std::future::pending::<()>().await;
                    }
                }
                Err(NetError::Cancelled)
            }
            None => Ok(None),
        }
    }
}

#[async_trait]
impl Transport for FakeTransport {
    async fn send(
        &self,
        body: Vec<u8>,
        key: &ApiKey,
        cancel: CancelSignal,
    ) -> Result<Reply, NetError> {
        let text = String::from_utf8(body).expect("request bodies are UTF-8");
        self.bodies
            .lock()
            .unwrap()
            .push(serde_json::from_str(&text).expect("request bodies are JSON"));
        self.raw.lock().unwrap().push(text);
        self.keys.lock().unwrap().push(key.expose().to_owned());
        let next = self
            .script
            .lock()
            .unwrap()
            .pop_front()
            .expect("the test scripted another answer");
        let stream = |events: &[Value], hang: Option<CancelSignal>| {
            // Small chunks, so events and UTF-8 sequences split across them.
            let bytes = sse_bytes(events);
            Reply {
                status: 200,
                body: ReplyBody::Stream(Box::new(Chunks {
                    chunks: bytes.chunks(7).map(<[u8]>::to_vec).collect(),
                    hang,
                })),
            }
        };
        match next {
            Scripted::Events(events) => Ok(stream(&events, None)),
            Scripted::Hang(events) => Ok(stream(&events, Some(cancel))),
            Scripted::Status(status, body) => Ok(Reply {
                status,
                body: ReplyBody::Error(body.as_bytes().to_vec()),
            }),
            Scripted::Net(e) => Err(e),
        }
    }
}

// ---- Stream builders ----------------------------------------------------------------------

pub fn start(input_tokens: u64) -> Value {
    json!({"type":"message_start","message":{"id":"msg_x","type":"message","role":"assistant","content":[],"model":"claude-opus-5-5","usage":{"input_tokens":input_tokens,"cache_read_input_tokens":1000,"cache_creation_input_tokens":10,"output_tokens":1}}})
}

pub fn stop(reason: &str, output_tokens: u64) -> Vec<Value> {
    vec![
        json!({"type":"message_delta","delta":{"stop_reason":reason,"stop_sequence":null},"usage":{"output_tokens":output_tokens}}),
        json!({"type":"message_stop"}),
    ]
}

pub fn text_block(index: u64, text: &str) -> Vec<Value> {
    vec![
        json!({"type":"content_block_start","index":index,"content_block":{"type":"text","text":""}}),
        json!({"type":"content_block_delta","index":index,"delta":{"type":"text_delta","text":text}}),
        json!({"type":"content_block_stop","index":index}),
    ]
}

pub fn thinking_block(index: u64, note: &str) -> Vec<Value> {
    vec![
        json!({"type":"content_block_start","index":index,"content_block":{"type":"thinking","thinking":"","signature":""}}),
        json!({"type":"content_block_delta","index":index,"delta":{"type":"thinking_delta","thinking":note}}),
        json!({"type":"content_block_delta","index":index,"delta":{"type":"signature_delta","signature":"c2ln"}}),
        json!({"type":"content_block_stop","index":index}),
    ]
}

pub fn tool_block(index: u64, id: &str, name: &str, input: &Value) -> Vec<Value> {
    let json = input.to_string();
    let (a, b) = json.split_at(json.len() / 2);
    vec![
        json!({"type":"content_block_start","index":index,"content_block":{"type":"tool_use","id":id,"name":name,"input":{}}}),
        json!({"type":"content_block_delta","index":index,"delta":{"type":"input_json_delta","partial_json":a}}),
        json!({"type":"content_block_delta","index":index,"delta":{"type":"input_json_delta","partial_json":b}}),
        json!({"type":"content_block_stop","index":index}),
    ]
}

/// A whole response: `message_start`, the blocks, the stop.
pub fn response(blocks: Vec<Vec<Value>>, reason: &str) -> Vec<Value> {
    let mut events = vec![start(100)];
    events.extend(blocks.into_iter().flatten());
    events.extend(stop(reason, 20));
    events
}

// ---- A small PC ---------------------------------------------------------------------------

pub const NIC_ID: &str = r"PCI\VEN_10EC&DEV_8168&SUBSYS_86771043&REV_15\4&2B7A3C5D&0&00E5";
pub const GPU_ID: &str = r"PCI\VEN_10DE&DEV_2504&SUBSYS_88651043&REV_A1\4&1C3D2E7F&0&0008";
pub const DISK_ID: &str = r"SCSI\DISK&VEN_NVME&PROD_SAMSUNG\5&2F4A1B3C&0&000000";
pub const USER: &str = "Zeynep";
pub const COMPUTER: &str = "DESKTOP-Q7X9KL";
pub const PROFILE: &str = r"C:\Users\Zeynep";

fn device(id: &str, name: &str, class: &str, problem: Option<u32>) -> Device {
    Device {
        id: DeviceId::from(id),
        name: name.into(),
        manufacturer: Some("Realtek".into()),
        class_name: Some(class.into()),
        class_description: None,
        class_guid: None,
        category: DeviceCategory::from_class_name(class),
        hardware_ids: vec![id.split('\\').take(2).collect::<Vec<_>>().join("\\")],
        compatible_ids: Vec::new(),
        state: DevNodeState {
            present: true,
            started: problem.is_none(),
            disabled: false,
            problem: problem.map(ProblemCode),
            problem_status: None,
            hidden: false,
            raw_device_ok: false,
        },
        driver: Some(InstalledDriver {
            inf_name: "oem12.inf".into(),
            inf_section: None,
            provider: Some("Realtek".into()),
            version: Some("10.60.1.2024".parse().unwrap()),
            date: DriverDate::new(2024, 3, 1),
            description: Some(name.into()),
            matching_device_id: None,
            rank: None,
            signature: None,
            inbox: None,
        }),
        location: None,
        parent: None,
    }
}

fn view(device: Device, status: DeviceStatus) -> DeviceView {
    DeviceView {
        device,
        status,
        check: CheckState::Complete,
        no_driver_reason: None,
        driver_warnings: Vec::new(),
        best_candidate: None,
        best_candidate_installable: false,
        changed_since_install: None,
        links: Vec::new(),
    }
}

pub fn system() -> SystemInfo {
    SystemInfo {
        manufacturer: Some("ASUSTeK COMPUTER INC.".into()),
        product_name: Some("ROG STRIX B550-F".into()),
        product_version: None,
        sku: None,
        family: None,
        baseboard_manufacturer: None,
        baseboard_product: None,
        bios_version: None,
        bios_release_date: None,
        chassis_type: Some(3),
        form_factor: FormFactor::Desktop,
        oem: OemVendor::Asus,
        os: OsInfo {
            product_name: "Windows 11 Pro".into(),
            version: "10.0.26200".into(),
            build: 26_200,
            ubr: 7000,
            display_version: Some("25H2".into()),
            native_arch: Arch::X64,
            process_arch: Arch::X64,
        },
        policy: UpdatePolicy {
            wsus_server: Some("wsus.corp.example".into()),
            ..UpdatePolicy::default()
        },
        memory_integrity: MemoryIntegrity::Running,
        managed: false,
        read_only: false,
    }
}

pub fn candidate(
    id: &str,
    device: &str,
    verdict: Verdict,
    method: InstallMethod,
) -> DriverCandidate {
    DriverCandidate {
        id: CandidateId::from(id),
        device_id: DeviceId::from(device),
        source: SourceId::MicrosoftUpdateCatalog,
        trust: TrustTier::OfficialCatalog,
        title: format!("Driver {id} for {USER}'s PC"),
        provider: Some("Realtek".into()),
        version: Some("10.75.425.2026".parse().unwrap()),
        date: DriverDate::new(2026, 5, 4),
        matched: None,
        os_applicability: None,
        arch: None,
        inf_class: None,
        optional: false,
        package: None,
        install_method: method,
        signature: SignatureKind::Whql,
        estimated_rank: None,
        verdict,
        risks: Vec::new(),
        reasons: Vec::new(),
        not_applicable: None,
        os_label_class: None,
        hidden_by_default: false,
        data_as_of: None,
        checked_at: None,
    }
}

pub struct FakeWorld {
    pub snapshot: Option<InventorySnapshot>,
    pub candidates: Vec<DriverCandidate>,
    pub log: Vec<LogRecord>,
    pub history: Vec<HistoryEntry>,
}

impl FakeWorld {
    pub fn pc() -> Arc<Self> {
        let nic = view(
            device(NIC_ID, "Realtek PCIe GbE Family Controller", "Net", None),
            DeviceStatus::UpdateAvailable,
        );
        let gpu = view(
            device(GPU_ID, "NVIDIA GeForce RTX 3060", "Display", Some(43)),
            DeviceStatus::Unknown,
        );
        let mut disk_device = device(DISK_ID, "Samsung SSD 980 PRO", "DiskDrive", None);
        disk_device.state.present = false;
        let disk = view(disk_device, DeviceStatus::UpdateAvailable);
        let candidates = vec![
            candidate(
                "cand-nic-offer",
                NIC_ID,
                Verdict::BetterRank,
                InstallMethod::InfPackage,
            ),
            candidate(
                "cand-nic-pending",
                NIC_ID,
                Verdict::NeedsPackage,
                InstallMethod::InfPackage,
            ),
            candidate(
                "cand-gpu-wu",
                GPU_ID,
                Verdict::Newer,
                InstallMethod::WindowsUpdateOnly,
            ),
            candidate(
                "cand-disk",
                DISK_ID,
                Verdict::Newer,
                InstallMethod::InfPackage,
            ),
        ];
        let log = vec![
            LogRecord {
                at: "2026-12-15T09:00:00Z".into(),
                level: LogLevel::Info,
                message: "search started".into(),
                job_id: None,
                device_id: None,
            },
            LogRecord {
                at: "2026-12-15T09:01:00Z".into(),
                level: LogLevel::Error,
                message: format!(
                    r"download failed for {NIC_ID}: could not write {PROFILE}\AppData\Local\DriverManager\cache on {COMPUTER}"
                ),
                job_id: None,
                device_id: Some(DeviceId::from(NIC_ID)),
            },
            LogRecord {
                at: "2026-12-15T09:02:00Z".into(),
                level: LogLevel::Warn,
                message: "slow source".into(),
                job_id: None,
                device_id: None,
            },
        ];
        let history = vec![HistoryEntry {
            id: "h1".into(),
            job_id: "j1".into(),
            at: "2026-12-14T10:00:00Z".into(),
            action: HistoryAction::Install,
            reverts: None,
            device_id: DeviceId::from(NIC_ID),
            device_name: "Realtek PCIe GbE Family Controller".into(),
            source: Some(SourceId::MicrosoftUpdateCatalog),
            from: None,
            to: None,
            package_sha256: Some("ab".repeat(32)),
            published_inf: Some("oem12.inf".into()),
            package_added_by_job: true,
            backup_dir: Some(format!(r"{PROFILE}\AppData\Local\DriverManager\backups\h1")),
            restore_point_sequence: Some(41),
            outcome: ItemOutcome::Cancelled,
            rollback: RollbackAvailability::Available,
        }];
        Arc::new(Self {
            snapshot: Some(InventorySnapshot {
                taken_at: "2026-12-15T08:59:00Z".into(),
                system: system(),
                devices: vec![nic, gpu, disk],
            }),
            candidates,
            log,
            history,
        })
    }
}

#[async_trait]
impl World for FakeWorld {
    fn snapshot(&self) -> Option<InventorySnapshot> {
        self.snapshot.clone()
    }

    fn search_status(&self) -> SearchStatus {
        SearchStatus {
            last_finished_at: Some("2026-12-15T09:03:00Z".into()),
            running: false,
        }
    }

    async fn device_detail(&self, id: &DeviceId) -> Result<DeviceDetail, AppError> {
        let view = self
            .snapshot
            .as_ref()
            .and_then(|s| s.devices.iter().find(|v| v.device.id == *id).cloned())
            .ok_or_else(|| AppError::new(dm_core::error::ErrorCode::NotFound, "no device"))?;
        Ok(DeviceDetail {
            view,
            candidates: self
                .candidates
                .iter()
                .filter(|c| c.device_id == *id)
                .cloned()
                .collect(),
            history: self
                .history
                .iter()
                .filter(|h| h.device_id == *id)
                .cloned()
                .collect(),
            coverage: Vec::new(),
            no_driver: None,
        })
    }

    async fn history(&self, limit: u32) -> Result<Vec<HistoryEntry>, AppError> {
        Ok(self.history.iter().take(limit as usize).cloned().collect())
    }

    async fn log(&self, limit: u32) -> Result<Vec<LogRecord>, AppError> {
        let skip = self.log.len().saturating_sub(limit as usize);
        Ok(self.log[skip..].to_vec())
    }

    fn candidate(&self, id: &CandidateId) -> Option<DriverCandidate> {
        self.candidates.iter().find(|c| c.id == *id).cloned()
    }

    fn private_strings(&self) -> PrivateStrings {
        PrivateStrings {
            user_name: Some(USER.into()),
            computer_name: Some(COMPUTER.into()),
            profile_dir: Some(PROFILE.into()),
        }
    }
}
