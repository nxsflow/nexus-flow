//! `write_repository_account` (NXS-588): the desktop sync setup writes `[sync] account` into the
//! `nexus-flow.toml` of the repository once this device is in an account and the file names none,
//! as it writes `[sync] stage`. The identity is the one of the account the device's own database
//! holds, never one the sign-in names. A file that names the same account is left as it was, and
//! one that names another account is never overwritten. A device that is in no account yet writes
//! nothing and creates no database.

mod common;

use std::collections::hash_map::RandomState;
use std::fs;
use std::hash::{BuildHasher, Hasher};

use common::{block_on, options, scratch};
use nexus_flow_facade::{
    init_with, repository_account, write_repository_account, Engine, RepositoryAccount,
};
use nexus_flow_store::config::Config;

/// A generated identity, 64 lowercase hex digits, from the standard library's random hash keys.
fn identity() -> String {
    (0..4)
        .map(|_| format!("{:016x}", RandomState::new().build_hasher().finish()))
        .collect()
}

#[test]
fn a_file_that_names_no_account_gets_the_one_the_device_is_in() {
    let base = scratch("write-account-none");
    let repo = base.join("repo");
    block_on(init_with(&repo, options(&base.join("data")))).unwrap();
    let before = fs::read_to_string(repo.join("nexus-flow.toml")).unwrap();

    let written = block_on(write_repository_account(&repo, options(&base.join("data")))).unwrap();

    assert_eq!(written, RepositoryAccount::Written);
    let own = block_on(Engine::device_account_with(options(&base.join("data"))))
        .unwrap()
        .expect("the device is in an account");
    assert_eq!(repository_account(&repo).unwrap(), Some(own));
    let after = fs::read_to_string(repo.join("nexus-flow.toml")).unwrap();
    assert!(after.starts_with(&before), "{after}");
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_file_that_names_the_same_account_is_left_as_it_was() {
    let base = scratch("write-account-same");
    let repo = base.join("repo");
    block_on(init_with(&repo, options(&base.join("data")))).unwrap();
    block_on(write_repository_account(&repo, options(&base.join("data")))).unwrap();
    let before = fs::read_to_string(repo.join("nexus-flow.toml")).unwrap();

    let again = block_on(write_repository_account(&repo, options(&base.join("data")))).unwrap();

    assert_eq!(again, RepositoryAccount::Same);
    assert_eq!(
        fs::read_to_string(repo.join("nexus-flow.toml")).unwrap(),
        before
    );
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_file_that_names_another_account_is_never_overwritten() {
    let base = scratch("write-account-other");
    let repo = base.join("repo");
    block_on(init_with(&repo, options(&base.join("data")))).unwrap();
    let file = repo.join("nexus-flow.toml");
    let named = format!(
        "{}\n[sync]\naccount = \"{}\"\n",
        fs::read_to_string(&file).unwrap(),
        identity()
    );
    fs::write(&file, &named).unwrap();

    let written = block_on(write_repository_account(&repo, options(&base.join("data")))).unwrap();

    assert_eq!(written, RepositoryAccount::Other);
    assert_eq!(fs::read_to_string(&file).unwrap(), named);
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_device_in_no_account_yet_writes_nothing_and_creates_no_database() {
    let base = scratch("write-account-no-device");
    let repo = base.join("repo");
    Config::new("sp_r").write_new(&repo).unwrap();
    let before = fs::read_to_string(repo.join("nexus-flow.toml")).unwrap();
    let setup = options(&base.join("data"));

    let written = block_on(write_repository_account(&repo, setup.clone())).unwrap();

    assert_eq!(written, RepositoryAccount::NoAccount);
    assert_eq!(
        fs::read_to_string(repo.join("nexus-flow.toml")).unwrap(),
        before
    );
    assert!(!setup.data.device().exists(), "writing created a database");
    fs::remove_dir_all(&base).unwrap();
}
