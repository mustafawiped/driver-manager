// Deny by default (ARCHITECTURE.md 14.2): only the commands listed here get
// `allow-<command>` permissions, and `capabilities/main.json` grants them to the main
// window. Each phase adds its own commands; Phase 2 has three.
fn main() {
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(
        tauri_build::AppManifest::new().commands(&[
            "get_system_info",
            "scan_devices",
            "get_device_detail",
        ]),
    ))
    .expect("failed to run tauri-build");
}
