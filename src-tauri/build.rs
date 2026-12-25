// Deny by default (ARCHITECTURE.md 14.2): only the commands listed here get
// `allow-<command>` permissions, and `capabilities/main.json` grants them to the main
// window. All 23 commands of CONTRACTS.md section 18, and the 6 assistant commands (D45).
fn main() {
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(
        tauri_build::AppManifest::new().commands(&[
            "get_system_info",
            "scan_devices",
            "get_device_detail",
            "list_sources",
            "search_updates",
            "cancel_search",
            "plan_install",
            "plan_rollback",
            "plan_delete_backup",
            "plan_remove",
            "plan_reinstall",
            "execute_plan",
            "cancel_job",
            "list_history",
            "list_log",
            "get_restore_status",
            "get_settings",
            "set_settings",
            "get_language",
            "get_allowlist",
            "open_link",
            "open_logs_folder",
            "check_update",
            "install_update",
            "get_assistant_status",
            "set_assistant_key",
            "clear_assistant_key",
            "assistant_send",
            "assistant_cancel",
            "assistant_reset",
        ]),
    ))
    .expect("failed to run tauri-build");
}
