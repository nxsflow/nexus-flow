//! The sign-in's refresh token in the platform's key store (RFC 0001, "Public surfaces this RFC
//! brings": service `nexus-flow`, the account [`super::SignInItem`] names): the Keychain on macOS, the
//! Credential Manager on Windows and the Secret Service on Linux, through `keyring-core`, as
//! NoCentralDB keeps the device's keys. The token is never written into a file.

use std::sync::Arc;

use keyring_core::{CredentialStore, Entry, Error};

use super::{KeyStoreError, KEY_STORE_SERVICE};

/// What a key store reports beside a failed read, write or removal of an item (NXS-576).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
enum Keychain {
    /// The keychain was locked before or after the call: it was never searched.
    Locked,
    /// The keychain is unlocked and holds the item.
    Holds,
    /// The keychain is unlocked and does not hold the item, or the key store is no keychain.
    Lacks,
}

/// What nxs says of a locked keychain.
const LOCKED: &str =
    "the macOS keychain is locked: unlock it in Keychain Access, or log in again, and run the command again";

pub(super) fn get(account: &str) -> Result<Option<String>, KeyStoreError> {
    let before = unlocked();
    match entry(account)?.get_password() {
        Ok(token) => Ok(Some(token)),
        Err(Error::NoEntry) => Ok(None),
        Err(e) => Err(failed(account, e, || probe(account, before))),
    }
}

pub(super) fn set(account: &str, token: &str) -> Result<(), KeyStoreError> {
    let before = unlocked();
    entry(account)?
        .set_password(token)
        .map_err(|e| failed(account, e, || probe(account, before)))
}

pub(super) fn delete(account: &str) -> Result<(), KeyStoreError> {
    let before = unlocked();
    match entry(account)?.delete_credential() {
        Ok(()) | Err(Error::NoEntry) => Ok(()),
        Err(e) => Err(failed(account, e, || probe(account, before))),
    }
}

fn entry(account: &str) -> Result<Entry, KeyStoreError> {
    store()
        .map_err(unreachable)?
        .build(KEY_STORE_SERVICE, account, None)
        .map_err(unreachable)
}

/// What a read, a write or a removal of the item of `account` that failed with `e` means (NXS-576).
/// After a failure of the platform's own, `probe` asks the keychain: one that is unlocked and
/// holds the item refuses it to this build; a locked one says so, with how to unlock it; any
/// other failure is a key store that cannot be reached.
fn failed(account: &str, e: Error, probe: impl FnOnce() -> Keychain) -> KeyStoreError {
    if !matches!(e, Error::PlatformFailure(_) | Error::NoStorageAccess(_)) {
        return unreachable(e);
    }
    match probe() {
        Keychain::Holds => KeyStoreError::Refused {
            account: account.to_owned(),
        },
        Keychain::Locked => KeyStoreError::Unreachable(LOCKED.to_owned()),
        Keychain::Lacks => unreachable(e),
    }
}

fn unreachable(e: Error) -> KeyStoreError {
    KeyStoreError::Unreachable(e.to_string())
}

/// What the macOS keychain reports beside a failed call on the item of `account`, where `before`
/// says whether it was unlocked just before the call. It counts as unlocked only when it was
/// unlocked before and after, so one that locks in between is no refusal, and only an unlocked
/// keychain is searched, by the item's attributes alone: that never asks the person anything and
/// never reads the token, as NoCentralDB looks at the device keys' item.
#[cfg(target_os = "macos")]
fn probe(account: &str, before: bool) -> Keychain {
    if !(before && unlocked()) {
        return Keychain::Locked;
    }
    let spec = std::collections::HashMap::from([("service", KEY_STORE_SERVICE), ("user", account)]);
    match store().and_then(|store| store.search(&spec)) {
        Ok(found) if !found.is_empty() => Keychain::Holds,
        _ => Keychain::Lacks,
    }
}

/// Elsewhere a key store that fails is taken as one that cannot be reached: the Secret Service
/// shows the items of a locked collection, which is no refusal.
#[cfg(not(target_os = "macos"))]
fn probe(_account: &str, _before: bool) -> Keychain {
    Keychain::Lacks
}

/// Whether the user's default keychain, the one the store keeps the item in, reports itself
/// unlocked (`kSecUnlockStateStatus`).
#[cfg(target_os = "macos")]
fn unlocked() -> bool {
    use core_foundation::base::TCFType;
    use security_framework::os::macos::keychain::{SecKeychain, SecPreferencesDomain};

    #[link(name = "Security", kind = "framework")]
    unsafe extern "C" {
        fn SecKeychainGetStatus(keychain: *const std::ffi::c_void, status: *mut u32) -> i32;
    }

    const UNLOCKED: u32 = 1;
    let Ok(keychain) = SecKeychain::default_for_domain(SecPreferencesDomain::User) else {
        return false;
    };
    let mut status = 0u32;
    // SAFETY: `keychain` is a live keychain reference for the whole call, and `status` is a valid
    // place for the one u32 the call writes.
    let result =
        unsafe { SecKeychainGetStatus(keychain.as_concrete_TypeRef().cast(), &mut status) };
    result == 0 && status & UNLOCKED != 0
}

#[cfg(not(target_os = "macos"))]
fn unlocked() -> bool {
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
            account: "manufaktio-staging".to_owned(),
        }
    }

    /// NXS-576: a key store that fails a read, a write or a removal while it is unlocked and
    /// holds the item refuses the item to this build; one that does not hold it cannot be
    /// reached.
    #[test]
    fn a_failure_while_the_store_holds_the_item_is_a_refusal() {
        assert_eq!(
            failed("manufaktio-staging", platform_failure(), || Keychain::Holds),
            refused()
        );
        assert_eq!(
            failed(
                "manufaktio-staging",
                Error::NoStorageAccess("refused".into()),
                || { Keychain::Holds }
            ),
            refused()
        );
        assert!(matches!(
            failed("manufaktio-staging", platform_failure(), || Keychain::Lacks),
            KeyStoreError::Unreachable(_)
        ));
    }

    /// NXS-576: a locked keychain is reported as locked, with how to unlock it, and is never
    /// taken for a refusal.
    #[test]
    fn a_locked_keychain_is_reported_as_locked() {
        let failure = failed("manufaktio-staging", platform_failure(), || {
            Keychain::Locked
        });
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
        let failure = failed("manufaktio-staging", Error::NoDefaultStore, || {
            panic!("the store is not searched")
        });
        assert!(
            matches!(failure, KeyStoreError::Unreachable(_)),
            "{failure:?}"
        );
    }
}
