//! The sign-in's refresh token in the platform's key store (RFC 0001, "Public surfaces this RFC
//! brings": service `nexus-flow`, account `manufaktio-<stage>`): the Keychain on macOS, the
//! Credential Manager on Windows and the Secret Service on Linux, through `keyring-core`, as
//! NoCentralDB keeps the device's keys. The token is never written into a file.

use std::sync::Arc;

use keyring_core::{CredentialStore, Entry, Error};

use super::KeyStoreError;

/// The service of every entry nxs writes.
const SERVICE: &str = "nexus-flow";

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
        .build(SERVICE, &format!("manufaktio-{stage}"), None)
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
