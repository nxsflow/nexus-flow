//! A look at a persistent database without opening it (NXS-586): [`memory_exists::exists`], the
//! store's side of the browser package's `exists(name)`, answers what a place holds, nothing, an
//! account database, or a pairing database that was paired or still waits, and creates and
//! changes nothing. manufakt.io's pages call it to choose between `openPersistent`, which creates
//! an account under a name not opened before, and `openForPairing`. Natively, in a folder with the
//! keys in a file there; the browser looks at the same database on OPFS.

mod common;

use std::fs;
use std::path::Path;

use common::{block_on, scratch};
use nexus_flow_store::device_join;
use nexus_flow_store::members;
use nexus_flow_store::memory::{self, Place};
use nexus_flow_store::memory_exists::{self, DatabaseKind};
use nexus_flow_store::memory_pairing;
use nexus_flow_store::memory_recovery;
use nexus_flow_store::model;
use nexus_flow_store::opened::Opened;
use nexus_flow_store::token_relay::{RelayError, TokenRelay};
use nocentraldb::{Db, OpenOptions};

/// A relay nothing listens on.
fn nowhere() -> TokenRelay {
    TokenRelay::new(
        || async { Ok("ws://127.0.0.1:9".to_owned()) },
        |_identity| async { Err(RelayError::Unavailable) },
    )
}

fn persistent(folder: &Path) -> Opened {
    block_on(memory::open_persistent(Place::Folder(folder), nowhere())).unwrap()
}

fn for_pairing(folder: &Path) -> Opened {
    block_on(memory_pairing::open_persistent(
        Place::Folder(folder),
        nowhere(),
    ))
    .unwrap()
}

fn exists(folder: &Path) -> Option<DatabaseKind> {
    block_on(memory_exists::exists(Place::Folder(folder))).expect("the look succeeds")
}

/// Pairs a new database in `folder`, made for pairing, into `account`'s account, without a
/// relay, and closes it, as `memory_reopen`'s helper of the same name does.
fn pair_new(account: &Opened, folder: &Path) {
    let invitation = block_on(memory::invitation(&for_pairing(folder))).invitation;
    let answer = block_on(device_join::pair(account, &invitation))
        .expect("the account pairs the new database")
        .answer;
    let options = OpenOptions::new(model::LOCK)
        .path(folder.join("db"))
        .key_file(folder.join("member.keys"))
        .pairing();
    let waiting = block_on(Db::open(options)).unwrap();
    block_on(waiting.account().complete_pairing(&answer.parse().unwrap()))
        .expect("the new database completes its pairing");
}

/// Every file under `folder`, by its path, with its bytes.
fn files(folder: &Path) -> Vec<(String, Vec<u8>)> {
    let mut found = Vec::new();
    let mut dirs = vec![folder.to_path_buf()];
    while let Some(dir) = dirs.pop() {
        for entry in fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                dirs.push(path);
            } else {
                found.push((path.display().to_string(), fs::read(&path).unwrap()));
            }
        }
    }
    found.sort();
    found
}

#[test]
fn a_place_never_opened_holds_nothing_and_the_look_creates_nothing() {
    let base = scratch("memory-exists-nothing");
    let folder = base.join("browser");
    assert_eq!(exists(&folder), None, "nothing under a name never opened");
    assert!(!folder.exists(), "the look created no folder");
    assert_eq!(exists(&folder), None, "and still nothing on a second look");

    let made = for_pairing(&folder);
    assert_eq!(
        members::account_identity(&made),
        None,
        "the name is still free for a new pairing database"
    );
    drop(made);
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_database_that_created_its_account_is_an_account_database() {
    let base = scratch("memory-exists-account");
    let folder = base.join("browser");
    drop(persistent(&folder));
    assert_eq!(exists(&folder), Some(DatabaseKind::Account));
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_database_that_recovered_its_account_is_an_account_database() {
    let base = scratch("memory-exists-recovered");
    let other = block_on(memory::open(nowhere())).unwrap();
    let code = block_on(memory_recovery::recovery_code(&other))
        .unwrap()
        .unwrap();
    let folder = base.join("browser");
    let options = OpenOptions::new(model::LOCK)
        .path(folder.join("db"))
        .key_file(folder.join("member.keys"))
        .recover(&code.words().join(" "));
    drop(block_on(Db::open(options)).expect("the database recovers the account"));
    assert_eq!(exists(&folder), Some(DatabaseKind::Account));
    drop(code);
    drop(other);
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_pairing_database_not_paired_yet_is_waiting() {
    let base = scratch("memory-exists-waiting");
    let folder = base.join("browser");
    drop(for_pairing(&folder));
    assert_eq!(exists(&folder), Some(DatabaseKind::Waiting));
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_pairing_database_paired_into_an_account_is_paired() {
    let base = scratch("memory-exists-paired");
    let account = persistent(&base.join("account"));
    let folder = base.join("browser");
    pair_new(&account, &folder);
    assert_eq!(exists(&folder), Some(DatabaseKind::Paired));
    drop(account);
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn the_look_changes_no_file_of_a_database_of_any_kind() {
    let base = scratch("memory-exists-unchanged");
    let account = base.join("account");
    drop(persistent(&account));
    let waiting = base.join("waiting");
    drop(for_pairing(&waiting));
    let paired = base.join("paired");
    pair_new(&persistent(&account), &paired);

    for folder in [&account, &waiting, &paired] {
        let before = files(folder);
        assert!(exists(folder).is_some());
        assert_eq!(files(folder), before, "{} is unchanged", folder.display());
    }
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn an_account_database_looked_at_keeps_its_account_and_its_recovery_code() {
    let base = scratch("memory-exists-account-kept");
    let folder = base.join("browser");
    let made = persistent(&folder);
    let identity = members::account_identity(&made).unwrap();
    drop(made);

    assert_eq!(exists(&folder), Some(DatabaseKind::Account));
    let reopened = persistent(&folder);
    assert_eq!(
        members::account_identity(&reopened).as_deref(),
        Some(identity.as_str())
    );
    assert!(
        block_on(memory_recovery::recovery_code(&reopened))
            .unwrap()
            .is_some(),
        "the code is still kept"
    );
    drop(reopened);
    fs::remove_dir_all(&base).unwrap();
}
