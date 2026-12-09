//! The device's own account, outside any repository (RFC 0001, "Sync", **Using manufakt.io's
//! relay.**): `nxs sign-in` compares the identity manufakt.io's backend knows with the identity of
//! the account the device holds, and creates the device's account when the backend knows none and
//! the device holds none. Reading never creates a database; creating makes the device's database
//! and its account.

mod common;

use std::fs;

use common::{block_on, options, scratch};
use nexus_flow_facade::Engine;

#[test]
fn a_device_without_a_database_holds_no_account_and_reading_creates_none() {
    let base = scratch("device-account-none");
    let setup = options(&base.join("data"));

    let identity = block_on(Engine::device_account_with(setup.clone())).unwrap();

    assert_eq!(identity, None);
    assert!(!setup.data.device().exists(), "reading created a database");
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn creating_the_device_account_gives_its_identity_and_reading_gives_it_again() {
    let base = scratch("device-account-create");
    let setup = options(&base.join("data"));

    let created = block_on(Engine::device_account_create_with(setup.clone())).unwrap();
    let read = block_on(Engine::device_account_with(setup)).unwrap();

    let identity = created.expect("an identity");
    assert_eq!(identity.len(), 64);
    assert!(identity
        .chars()
        .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()));
    assert_eq!(read, Some(identity));
    fs::remove_dir_all(&base).unwrap();
}
