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
        Err(e) => Err(failed(e)),
    }
}

pub(super) fn set(stage: &str, token: &str) -> Result<(), KeyStoreError> {
    entry(stage)?.set_password(token).map_err(failed)
}

pub(super) fn delete(stage: &str) -> Result<(), KeyStoreError> {
    match entry(stage)?.delete_credential() {
        Ok(()) | Err(Error::NoEntry) => Ok(()),
        Err(e) => Err(failed(e)),
    }
}

fn entry(stage: &str) -> Result<Entry, KeyStoreError> {
    store()
        .map_err(failed)?
        .build(KEY_STORE_SERVICE, &key_store_account(stage), None)
        .map_err(failed)
}

fn failed(e: Error) -> KeyStoreError {
    KeyStoreError(e.to_string())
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

    /// NXS-576: a key store that fails a read, a write or a removal while it holds the item
    /// refuses the item to this build; one that does not hold it cannot be reached.
    #[test]
    fn a_failure_while_the_store_holds_the_item_is_a_refusal() {
        assert_eq!(
            failed("staging", platform_failure(), || true),
            KeyStoreError::Refused {
                stage: "staging".to_owned()
            }
        );
        assert_eq!(
            failed("staging", Error::NoStorageAccess("refused".into()), || true),
            KeyStoreError::Refused {
                stage: "staging".to_owned()
            }
        );
        assert!(matches!(
            failed("staging", platform_failure(), || false),
            KeyStoreError::Unreachable(_)
        ));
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
