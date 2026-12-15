//! Development tool: scans this PC and runs `search_updates` the way the app does, with
//! the real Windows Update, Microsoft Update Catalog and Driver Store sources, then prints
//! what each source did and what each device got.
//!
//! ```text
//! cargo run -p driver-manager --example search_live -- <data folder> [--local-only]
//! ```
//!
//! Network traffic: Windows Update searches made by WUA itself, and metadata requests to
//! `www.catalog.update.microsoft.com` (device hardware IDs, update IDs). `--local-only`
//! runs the Driver Store only and sends nothing anywhere. The data folder receives the
//! Catalog cache and the offer history; use a scratch folder, not the app's own. The
//! app's settings are not read or written. Unprivileged; nothing is downloaded or
//! installed.

use std::{
    collections::BTreeMap,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::Instant,
};

use dm_core::{
    ids::SourceId,
    ipc::{ScanOptions, SearchEvent, SearchRequest, SourceOutcome},
    settings::Settings,
};
use dm_pipeline::search::{EventSink, SearchConfig, SearchInput, SearchState};
use dm_sources::{PlatformServices, RegistryConfig, SourceRegistry};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let data_dir = PathBuf::from(
        std::env::args()
            .nth(1)
            .ok_or("usage: search_live <data folder> [--local-only]")?,
    );
    let local_only = std::env::args().any(|a| a == "--local-only");
    std::fs::create_dir_all(&data_dir)?;
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;

    let hardware = Arc::new(dm_windows::WindowsInventory::new());
    let snapshot = runtime.block_on(dm_pipeline::inventory::scan(
        hardware,
        ScanOptions {
            include_not_present: false,
        },
    ))?;
    println!("{} devices scanned", snapshot.devices.len());

    let registry = SourceRegistry::new(
        PlatformServices {
            windows_update: Arc::new(dm_windows::WindowsUpdateSearcher::new()),
            driver_store: Arc::new(dm_windows::WindowsDriverStore::new()),
        },
        RegistryConfig {
            data_dir: Some(data_dir),
            catalog_concurrency: 1,
            languages: None,
        },
    )?;
    let mut settings = Settings {
        privacy_notice_accepted: true,
        ..Settings::default()
    };
    if local_only {
        for s in &mut settings.sources {
            s.enabled = s.id == SourceId::DriverStore;
        }
    }

    let events: Arc<Mutex<BTreeMap<&'static str, u32>>> = Arc::default();
    let counter = Arc::clone(&events);
    let started = Instant::now();
    let sink: EventSink = Arc::new(move |event: SearchEvent| {
        let kind = match &event {
            SearchEvent::SourceStarted(id) => {
                println!("[{:>6.1}s] {id:?} started", started.elapsed().as_secs_f32());
                "sourceStarted"
            }
            SearchEvent::SourceFinished(r) => {
                println!(
                    "[{:>6.1}s] {:?} finished",
                    started.elapsed().as_secs_f32(),
                    r.source
                );
                "sourceFinished"
            }
            SearchEvent::DeviceUpdated(_) => "deviceUpdated",
            SearchEvent::Progress(_) => "progress",
        };
        *counter.lock().unwrap().entry(kind).or_default() += 1;
    });

    let state = SearchState::new();
    let input = SearchInput {
        snapshot: snapshot.clone(),
        generation: 1,
        settings,
        sources: registry.sources(),
        request: SearchRequest {
            devices: None,
            sources: None,
            search_deeper: false,
            depth: Default::default(),
        },
        config: SearchConfig::default(),
    };
    let summary = runtime.block_on(state.run(input, sink))?;
    println!(
        "\nsearch took {:.1} s; events {:?}",
        started.elapsed().as_secs_f32(),
        events.lock().unwrap()
    );

    println!("\nSources:");
    for r in &summary.sources {
        let outcome = match &r.outcome {
            SourceOutcome::Ok => "ok".to_owned(),
            SourceOutcome::Skipped(why) => format!("skipped ({why})"),
            SourceOutcome::Failed(e) => format!("FAILED: {} {:?}", e.message, e.detail),
        };
        println!(
            "  {:?}: {outcome}; {} ms; planned {}, complete {}, partial {}, failed {}, not reached {}; {} results, {} candidates, {} queries; stopped {:?}",
            r.source,
            r.elapsed_ms,
            r.devices_planned,
            r.devices_complete,
            r.devices_partial,
            r.devices_failed,
            r.devices_not_reached,
            r.results,
            r.candidates,
            r.queries.len(),
            r.stopped,
        );
    }

    println!("\nDevices with candidates:");
    for update in &summary.devices {
        let Some(device) = snapshot
            .devices
            .iter()
            .find(|d| d.device.id == update.device_id)
        else {
            continue;
        };
        let detail = state.device_detail(Some((1, &snapshot)), &update.device_id)?;
        if detail.candidates.is_empty() && update.no_driver_reason.is_none() {
            continue;
        }
        println!(
            "- {} [{}]: {:?}, check {:?}, no-driver reason {:?}",
            device.device.name,
            update.device_id.redacted(),
            update.status,
            update.check,
            update.no_driver_reason
        );
        for c in detail.candidates.iter().filter(|c| !c.hidden_by_default) {
            let best = update.best_candidate.as_ref() == Some(&c.id);
            println!(
                "    {} {:?} | {} | {} {} | {:?} {:?} | risks {:?}",
                if best { "*" } else { " " },
                c.source,
                c.title,
                c.version
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "version to be confirmed".into()),
                c.date.map(|d| d.to_string()).unwrap_or_default(),
                c.verdict,
                c.install_method,
                c.risks,
            );
            for reason in c.reasons.iter().take(2) {
                println!("        - {}", reason.text);
            }
        }
        let hidden = detail
            .candidates
            .iter()
            .filter(|c| c.hidden_by_default)
            .count();
        if hidden > 0 {
            println!("    ({hidden} more in the all-candidates view)");
        }
    }
    Ok(())
}
