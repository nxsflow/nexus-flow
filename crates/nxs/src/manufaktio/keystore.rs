//! The sign-in's refresh token in the platform's key store (RFC 0001, "Public surfaces this RFC
//! brings": service `nexus-flow`, account `manufaktio-<stage>`): the Keychain on macOS, the
//! Credential Manager on Windows and the Secret Service on Linux, through `keyring-core`, as
//! NoCentralDB keeps the device's keys. The token is never written into a file.

use std::sync::Arc;

use keyring_core::{CredentialStore, Entry, Error};

use super::{key_store_account, KeyStoreError, KEY_STORE_SERVICE};

pub(super) fn get(stage: &str) -> Result<Option<String>, KeyStoreError> {
    match entry(stage)?.get_password() {
        Ok(token) => Ok(Some(token)),
        Err(Error::NoEntry) => Ok(None),
        Err(e) => Err(failed(stage, e, || holds(stage))),
    }
}

pub(super) fn set(stage: &str, token: &str) -> Result<(), KeyStoreError> {
    entry(stage)?
        .set_password(token)
        .map_err(|e| failed(stage, e, || holds(stage)))
}

pub(super) fn delete(stage: &str) -> Result<(), KeyStoreError> {
    match entry(stage)?.delete_credential() {
        Ok(()) | Err(Error::NoEntry) => Ok(()),
        Err(e) => Err(failed(stage, e, || holds(stage))),
    }
}

fn entry(stage: &str) -> Result<Entry, KeyStoreError> {
    store()
        .map_err(unreachable)?
        .build(KEY_STORE_SERVICE, &key_store_account(stage), None)
        .map_err(unreachable)
}

/// What a read, a write or a removal of the item of `stage` that failed with `e` means (NXS-576):
/// a key store that failed it while it holds the item, which `held` asks only after a failure of
/// the platform's own, refuses the item to this build; any other failure is a key store that
/// cannot be reached.
fn failed(stage: &str, e: Error, held: impl FnOnce() -> bool) -> KeyStoreError {
    let platform = matches!(e, Error::PlatformFailure(_) | Error::NoStorageAccess(_));
    match platform && held() {
        true => KeyStoreError::Refused {
            stage: stage.to_owned(),
        },
        false => unreachable(e),
    }
}

fn unreachable(e: Error) -> KeyStoreError {
    KeyStoreError::Unreachable(e.to_string())
}

/// Whether the macOS keychain holds the item of `stage`, found by its attributes alone, which
/// never reads the token. Elsewhere a key store that fails is taken as one that cannot be
/// reached: the Secret Service shows the items of a locked collection, which is no refusal.
#[cfg(target_os = "macos")]
fn holds(stage: &str) -> bool {
    let account = key_store_account(stage);
    let spec = std::collections::HashMap::from([
        ("service", KEY_STORE_SERVICE),
        ("user", account.as_str()),
    ]);
    store()
        .and_then(|store| store.search(&spec))
        .is_ok_and(|found| !found.is_empty())
}

#[cfg(not(target_os = "macos"))]
fn holds(_stage: &str) -> bool {
    false
}

#[cfg(target_os = "macos")]
fn store() -> Result<Arc<CredentialStore>, Error> {
    Ok(apple_native_keyring_store::keychain::Store::new()?)
}

#[cfg(target_os = "windows")]
fn store() -> Result<Arc<CredentialStore>, Error> {
    Ok(windows_native_keyring_store::Store::new()?)
}

#[cfg(all(
    unix,
    not(any(target_os = "macos", target_os = "ios", target_os = "android"))
))]
fn store() -> Result<Arc<CredentialStore>, Error> {
    Ok(zbus_secret_service_keyring_store::Store::new()?)
}

#[cfg(not(any(
    target_os = "macos",
    target_os = "windows",
    all(
        unix,
        not(any(target_os = "macos", target_os = "ios", target_os = "android"))
    )
)))]
fn store() -> Result<Arc<CredentialStore>, Error> {
    Err(Error::NoDefaultStore)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn platform_failure() -> Error {
        Error::PlatformFailure("An internal error has occurred.".into())
    }

    fn refused() -> KeyStoreError {
        KeyStoreError::Refused {
            stage: "staging".to_owned(),
        }
    }

    /// NXS-576: a key store that fails a read, a write or a removal while it is unlocked and
    /// holds the item refuses the item to this build; one that does not hold it cannot be
    /// reached.
    #[test]
    fn a_failure_while_the_store_holds_the_item_is_a_refusal() {
        assert_eq!(
            failed("staging", platform_failure(), || Keychain::Holds),
            refused()
        );
        assert_eq!(
            failed("staging", Error::NoStorageAccess("refused".into()), || {
                Keychain::Holds
            }),
            refused()
        );
        assert!(matches!(
            failed("staging", platform_failure(), || Keychain::Lacks),
            KeyStoreError::Unreachable(_)
        ));
    }

    /// NXS-576: a locked keychain is reported as locked, with how to unlock it, and is never
    /// taken for a refusal.
    #[test]
    fn a_locked_keychain_is_reported_as_locked() {
        let failure = failed("staging", platform_failure(), || Keychain::Locked);
        match failure {
            KeyStoreError::Unreachable(reason) => {
                assert!(reason.contains("locked"), "{reason}");
                assert!(reason.contains("unlock"), "{reason}");
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_store_that_is_not_there_is_never_asked_for_the_item() {
        let failure = failed("staging", Error::NoDefaultStore, || {
            panic!("the store is not searched")
        });
        assert!(
            matches!(failure, KeyStoreError::Unreachable(_)),
            "{failure:?}"
        );
    }
}
