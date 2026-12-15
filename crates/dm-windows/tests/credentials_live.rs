//! Live check of `WindowsSecretStore` against this user's Credential Manager. It writes
//! one entry with a unique test name and removes it again, so it is ignored by default:
//! run it by hand with `cargo test -p dm-windows --test credentials_live -- --ignored`.

#![cfg(windows)]

use dm_core::platform::SecretStore;
use dm_windows::WindowsSecretStore;

#[test]
#[ignore = "live: writes a test entry to Credential Manager and removes it"]
fn round_trips_a_value_and_deletes_it() {
    let store = WindowsSecretStore::new();
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or_default();
    let name = format!("DriverManager/Test-{}-{nanos}", std::process::id());

    assert_eq!(store.get(&name).expect("read before"), None);
    store
        .set(&name, "sk-ant-test-value-ünïcode")
        .expect("write");
    assert_eq!(
        store.get(&name).expect("read").as_deref(),
        Some("sk-ant-test-value-ünïcode")
    );
    store.set(&name, "second").expect("replace");
    assert_eq!(store.get(&name).expect("read").as_deref(), Some("second"));
    store.delete(&name).expect("delete");
    assert_eq!(store.get(&name).expect("read after"), None);
    // Deleting a value that is not there is fine.
    store.delete(&name).expect("delete again");
}
