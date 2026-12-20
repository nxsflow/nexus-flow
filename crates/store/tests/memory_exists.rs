//! A look at a persistent database without opening it (NXS-586): [`memory_exists::exists`], the
//! store's side of the browser package's `exists(name)`, answers what a place holds, nothing, an
//! account database, or a pairing database that was paired or still waits, and creates and
//! changes nothing. manufakt.io's pages call it to choose between `openPersistent`, which creates
//! an account under a name not opened before, and `openForPairing`. Natively, in a folder with the
//! keys in a file there; the browser looks at the same database on OPFS.

mod common;

use std::fs;
use std::path::Path;
use std::time::Duration;

use common::{block_on, scratch};
use ncdb_relay_server::local::{Options, TestRelay};
use nexus_flow_store::device_join;
use nexus_flow_store::members;
use nexus_flow_store::memory::{self, CaughtUpError, Place};
use nexus_flow_store::memory_exists::{self, DatabaseKind};
use nexus_flow_store::memory_pairing;
use nexus_flow_store::memory_recovery;
use nexus_flow_store::memory_spaces;
use nexus_flow_store::model;
use nexus_flow_store::opened::Opened;
use nexus_flow_store::token_relay::{RelayError, TokenRelay};
use nocentraldb::{Db, OpenOptions};

const WAIT: Option<Duration> = Some(Duration::from_secs(30));

fn token_relay(url: String) -> TokenRelay {
    TokenRelay::new(
        move || {
            let url = url.clone();
            async move { Ok(url) }
        },
        |_identity| async { Err(RelayError::Unavailable) },
    )
}

/// The SDK's waits read Tokio's timers, so they run on a runtime of their own.
fn on_runtime<F: std::future::Future>(future: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(future)
}

/// A relay nothing listens on.
fn nowhere() -> TokenRelay {
    token_relay("ws://127.0.0.1:9".to_owned())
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

/// The changes `opened` holds that no relay confirmed, as a sync that cannot reach its relay
/// reports them, as `memory_reopen`'s helper of the same name does.
fn unconfirmed(opened: &mut Opened) -> u64 {
    match block_on(memory_spaces::all_caught_up(
        opened,
        Some(Duration::from_millis(200)),
    )) {
        Err(CaughtUpError::TimedOut(behind)) => behind.unconfirmed,
        other => panic!("a sync with no relay times out: {other:?}"),
    }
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

#[test]
fn an_account_database_open_in_this_process_is_looked_at_without_disturbing_it() {
    let base = scratch("memory-exists-open-account");
    let folder = base.join("browser");
    let mut held = persistent(&folder);
    let identity = members::account_identity(&held).unwrap();

    let before = files(&folder);
    assert_eq!(exists(&folder), Some(DatabaseKind::Account));
    assert_eq!(files(&folder), before, "the look changed no file");

    assert_eq!(
        members::account_identity(&held).as_deref(),
        Some(identity.as_str()),
        "the open engine still reads its account"
    );
    pair_new(&held, &base.join("first"));
    assert!(
        unconfirmed(&mut held) > 0,
        "and still writes: its first pairing created the account space"
    );
    drop(held);
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_waiting_database_open_in_this_process_is_looked_at_without_disturbing_it() {
    let base = scratch("memory-exists-open-waiting");
    let account_folder = base.join("account");
    let made = persistent(&account_folder);
    let identity = members::account_identity(&made).unwrap();
    drop(made);
    let relay = TestRelay::start(Options::new().allow_identity(&identity)).unwrap();
    let folder = base.join("browser");

    on_runtime(async {
        let held =
            memory_pairing::open_persistent(Place::Folder(&folder), token_relay(relay.url()))
                .await
                .unwrap();
        let invitation = memory::invitation(&held).await.invitation;

        let before = files(&folder);
        assert_eq!(
            memory_exists::exists(Place::Folder(&folder)).await.unwrap(),
            Some(DatabaseKind::Waiting)
        );
        assert_eq!(files(&folder), before, "the look changed no file");

        assert_eq!(
            memory::invitation(&held).await.invitation,
            invitation,
            "the open engine still reads its member"
        );
        let mut account =
            memory::open_persistent(Place::Folder(&account_folder), token_relay(relay.url()))
                .await
                .unwrap();
        memory_spaces::all_caught_up(&mut account, WAIT)
            .await
            .unwrap();
        let wait = memory_pairing::wait_for_pairing(&held, &identity)
            .await
            .expect("the open engine still waits for the account");
        memory_pairing::pair_through_relay(&account, &invitation)
            .await
            .unwrap();
        wait.completed()
            .await
            .expect("and still writes: it completes its pairing");
        assert_eq!(
            members::account_identity(&held).as_deref(),
            Some(identity.as_str())
        );
        assert_eq!(
            memory_exists::exists(Place::Folder(&folder)).await.unwrap(),
            Some(DatabaseKind::Paired),
            "a look now answers that it was paired"
        );
    });
    fs::remove_dir_all(&base).unwrap();
}
