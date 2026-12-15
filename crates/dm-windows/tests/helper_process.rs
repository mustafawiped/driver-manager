//! The helper's process-wide setup, in a process of its own (it changes the whole test
//! process: DLL search order, mitigations, COM security). Harmless: it only restricts
//! this test process.

#![cfg(windows)]

#[test]
fn the_helper_process_setup_applies() {
    let applied = dm_windows::hardening::harden_process().expect("SetDefaultDllDirectories");
    // Windows 11 offers both mitigations.
    assert!(applied.image_load_policy, "{applied:?}");
    assert!(applied.redirection_trust, "{applied:?}");
    // The COM security of Microsoft's SRSetRestorePoint sample, once per process.
    let _com = dm_windows::restore::initialize_com_security().expect("CoInitializeSecurity");
    // The unprivileged restore point status still reads after both.
    use dm_core::platform::RestorePoints;
    let status = dm_windows::WindowsRestorePoints::new()
        .status()
        .expect("status");
    assert!(status.enabled.is_some());
}
