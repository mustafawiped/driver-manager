//! Development tool: scans this PC like `scan_devices` does and writes the
//! `InventorySnapshot` as JSON, so the UI's dev preview can show real data.
//!
//! ```text
//! cargo run -p driver-manager --example dump_snapshot -- ui/src/dev/snapshot.local.json
//! ```
//!
//! The file can hold device instance IDs that embed serial numbers; `*.local.json` under
//! `ui/src/dev` is git-ignored. Read-only, unprivileged.

use std::sync::Arc;

use dm_core::ipc::ScanOptions;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let out = std::env::args()
        .nth(1)
        .ok_or("usage: dump_snapshot <output.json> [--all]")?;
    let options = ScanOptions {
        include_not_present: std::env::args().any(|a| a == "--all"),
    };
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let hardware = Arc::new(dm_windows::WindowsInventory::new());
    let snapshot = runtime.block_on(dm_pipeline::inventory::scan(hardware, options))?;
    std::fs::write(&out, serde_json::to_string_pretty(&snapshot)?)?;
    println!("{} devices written to {out}", snapshot.devices.len());
    Ok(())
}
