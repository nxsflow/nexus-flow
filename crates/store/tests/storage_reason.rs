//! Why a browser database could not be opened (NXS-522): NoCentralDB's storage codes become an
//! `InitError::Storage` whose reason a page can show. A missing OPFS, as in a private window, is
//! `Unavailable`; storage another tab holds, or that failed, is `Failed`; files the browser dropped
//! while IndexedDB kept the keys are `Lost`. Every other code is no storage failure.

use nexus_flow_store::space::{storage_reason, InitError, StorageReason};
use nocentraldb::ErrorCode;

#[test]
fn the_sdks_storage_codes_name_a_storage_reason() {
    assert_eq!(
        storage_reason(ErrorCode::StorageUnavailable),
        Some(StorageReason::Unavailable)
    );
    assert_eq!(
        storage_reason(ErrorCode::StorageFailed),
        Some(StorageReason::Failed)
    );
    assert_eq!(
        storage_reason(ErrorCode::StorageLost),
        Some(StorageReason::Lost)
    );
    assert_eq!(storage_reason(ErrorCode::InvalidValue), None);
    assert_eq!(storage_reason(ErrorCode::KeyStoreUnavailable), None);
}

#[test]
fn a_storage_failure_says_what_the_sdk_said() {
    let error = InitError::Storage {
        reason: StorageReason::Failed,
        message: "the database is held by another tab".to_owned(),
    };
    assert!(
        error
            .to_string()
            .contains("the database is held by another tab"),
        "{error}"
    );
}
