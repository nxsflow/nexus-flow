//! Why a database could not be opened (NXS-522): NoCentralDB's storage codes become an
//! `InitError::Storage` whose reason a page can show. A missing OPFS, as in a private window, is
//! `Unavailable`; storage another tab holds, or that failed, is `Failed`; files the browser dropped
//! while IndexedDB kept the keys are `Lost`. Every other code is no storage failure. A macOS
//! keychain that refuses this build its keys is an error of its own, apart from a key store that
//! cannot be reached (NXS-525).

use nexus_flow_store::space::{
    open_error, storage_reason, InitError, StorageReason, KEYCHAIN_ADVICE,
};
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

/// NoCentralDB 0.6.0-beta.3's words for a macOS keychain that is unlocked and holds the database's
/// keys, but refuses them to this build (`keyStoreAccessDenied`, NXS-525).
const ACCESS_DENIED: &str =
    "the keystore holds this database's keys but refuses them to this build: \
the macOS keychain item (service nocentraldb, account /Users/a/data/device). Allow this build in \
Keychain Access, which keeps everything; or open the database at a new path and pair this device \
again, which is a new device";

#[test]
fn a_keychain_that_refuses_this_build_is_its_own_error_and_says_what_to_do() {
    let error = open_error(ErrorCode::KeyStoreAccessDenied, ACCESS_DENIED);

    assert!(
        !matches!(
            error,
            InitError::Database { .. } | InitError::KeyStoreUnavailable { .. }
        ),
        "neither a database error nor a key store that cannot be reached: {error:?}"
    );
    assert!(
        matches!(error, InitError::KeyStoreAccessDenied { .. }),
        "{error:?}"
    );
    let msg = error.to_string();
    assert!(
        msg.starts_with("the keystore holds this database's keys but refuses them to this build"),
        "the SDK's reason comes first: {msg}"
    );
    assert!(msg.contains("account /Users/a/data/device"), "{msg}");
    assert!(msg.contains("Keychain Access"), "{msg}");
    assert!(
        msg.contains("signed"),
        "a signed build is the other way: {msg}"
    );
    assert!(
        !msg.contains("new path"),
        "no advice nxs does not take: {msg}"
    );
}

#[test]
fn a_key_store_that_cannot_be_reached_stays_key_store_unavailable() {
    let error = open_error(
        ErrorCode::KeyStoreUnavailable,
        "no platform keystore is reachable (the keychain is locked); name a key file in key_file",
    );

    match error {
        InitError::KeyStoreUnavailable { reason } => {
            assert_eq!(
                reason,
                "no platform keystore is reachable (the keychain is locked)"
            )
        }
        other => panic!("{other:?}"),
    }
}

/// NXS-576: on a Mac the key store is there, and may only refuse an item another build stored, so
/// the hint of a key store that cannot be reached gives the keychain's advice first, and calls a
/// container one case, not the machine it runs on.
#[test]
fn a_key_store_that_cannot_be_reached_hints_at_a_refusal_before_a_container() {
    let msg = open_error(
        ErrorCode::KeyStoreUnavailable,
        "no platform keystore is reachable (the platform failed)",
    )
    .to_string();

    let hint = &msg[msg.find("Hint:").expect("a hint")..];
    assert!(hint.contains(KEYCHAIN_ADVICE), "{msg}");
    assert!(
        hint.find(KEYCHAIN_ADVICE) < hint.find("container"),
        "the keychain's advice comes first: {msg}"
    );
    assert!(!msg.contains("is never a device"), "{msg}");
    assert!(
        hint.contains("nxs session start --role pm --pairing"),
        "{msg}"
    );
}

/// NXS-681: NoCentralDB 0.7.0-beta.5 names the macOS keychain's status and what the call did when
/// the keychain fails (NXS-669). The status stays in the reason, so a report carries it, and the
/// error stays a key store that cannot be reached.
#[test]
fn a_keychain_failure_keeps_its_status_in_the_message() {
    for (did, status) in [
        ("reading", -25308),
        ("writing", -25299),
        ("removing", -25244),
    ] {
        let error = open_error(
            ErrorCode::KeyStoreUnavailable,
            &format!(
                "no platform keystore is reachable (the keychain failed {did} the entry, with \
                 status {status}); name a key file with key_file(path)"
            ),
        );

        let reason = match &error {
            InitError::KeyStoreUnavailable { reason } => reason.clone(),
            other => panic!("{other:?}"),
        };
        assert_eq!(
            reason,
            format!(
                "no platform keystore is reachable (the keychain failed {did} the entry, with \
                 status {status})"
            )
        );
        let msg = error.to_string();
        assert!(msg.contains(&format!("with status {status}")), "{msg}");
        assert!(
            !msg.contains("key_file"),
            "no advice nxs does not take: {msg}"
        );
    }
}
