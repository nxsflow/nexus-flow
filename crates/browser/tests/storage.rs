//! The kinds a persistent open rejects with (NXS-522), tested natively: a page tells a browser
//! without OPFS (`storage-unavailable`), a database another tab holds or whose storage failed
//! (`storage-failed`), and one whose files the browser dropped while it kept the keys
//! (`storage-lost`), each from the others; and an account database `openForPairing` refuses
//! (`not-for-pairing`, NXS-579).

use nexus_flow_browser::failure;
use nexus_flow_facade::{Error, InitError, StorageReason};
use serde_json::json;

fn storage(reason: StorageReason) -> Error {
    Error::Open(InitError::Storage {
        reason,
        message: "what the SDK said".to_owned(),
    })
}

#[test]
fn each_storage_reason_rejects_with_a_kind_of_its_own() {
    assert_eq!(
        failure(&storage(StorageReason::Unavailable)).kind,
        "storage-unavailable"
    );
    assert_eq!(
        failure(&storage(StorageReason::Failed)).kind,
        "storage-failed"
    );
    assert_eq!(failure(&storage(StorageReason::Lost)).kind, "storage-lost");
}

#[test]
fn a_storage_failure_keeps_the_sdks_message() {
    let lost = failure(&storage(StorageReason::Lost));
    assert_eq!(
        serde_json::to_value(&lost).unwrap(),
        json!({ "kind": "storage-lost", "message": lost.message })
    );
    assert!(lost.message.contains("what the SDK said"));
}

#[test]
fn an_account_database_opened_for_pairing_rejects_as_not_for_pairing() {
    let refused = failure(&Error::Open(InitError::NotForPairing));
    assert_eq!(refused.kind, "not-for-pairing");
    assert!(!refused.message.is_empty());
}
