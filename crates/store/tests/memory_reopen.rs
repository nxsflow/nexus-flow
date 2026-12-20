//! One opener reopens a browser database of either kind (NXS-579; RFC 0012, "What the browser
//! package builds"): [`memory::open_persistent`], the store's side of `openPersistent`, reopens the
//! account database it made with its account, its account space, its recovery code state and its
//! pairing through the relay, and reopens a database [`memory_pairing::open_persistent`] made,
//! paired or still waiting, without creating an account space of its own, also while the
//! account's account space has not reached it. Natively, in a folder with the keys in a file
//! there; the browser opens the same database on OPFS with its keys in IndexedDB.
//!
//! The account space is not one a page lists, so these tests see it by what the database holds
//! that no relay confirmed: a database that syncs with no relay keeps every change it wrote, and
//! an account space it creates adds its genesis and records there.

mod common;

use std::fs;
use std::path::Path;
use std::time::Duration;

use common::{block_on, scratch};
use ncdb_relay_server::local::{Options, TestRelay};
use nexus_flow_store::device_join;
use nexus_flow_store::members;
use nexus_flow_store::memory::{self, CaughtUpError, Place};
use nexus_flow_store::memory_pairing;
use nexus_flow_store::memory_recovery;
use nexus_flow_store::memory_spaces;
use nexus_flow_store::model;
use nexus_flow_store::opened::Opened;
use nexus_flow_store::space::InitError;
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

/// A relay nothing listens on: the database keeps every change it writes unconfirmed.
fn nowhere() -> TokenRelay {
    token_relay("ws://127.0.0.1:9".to_owned())
}

/// The SDK's waits read Tokio's timers, so they run on a runtime of their own.
fn on_runtime<F: std::future::Future>(future: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(future)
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

/// Pairs a new database in `folder`, made for pairing, into `account`'s account, without a
/// relay, and closes it: the account's account space never reaches it. The new database
/// completes its pairing with the SDK directly, as its waiting side does once the answer arrives;
/// the folder's layout is [`Place::Folder`]'s.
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
/// reports them.
fn unconfirmed(opened: &mut Opened) -> u64 {
    match block_on(memory_spaces::all_caught_up(
        opened,
        Some(Duration::from_millis(200)),
    )) {
        Err(CaughtUpError::TimedOut(behind)) => behind.unconfirmed,
        other => panic!("a sync with no relay times out: {other:?}"),
    }
}

#[test]
fn an_account_database_reopened_keeps_its_account_and_its_recovery_code_until_confirmed() {
    let base = scratch("memory-reopen-account");
    let folder = base.join("browser");
    let made = persistent(&folder);
    let identity = members::account_identity(&made).expect("the database created an account");
    let words = block_on(memory_recovery::recovery_code(&made))
        .unwrap()
        .expect("the account's code")
        .words();
    drop(made);

    let reopened = persistent(&folder);
    assert_eq!(
        members::account_identity(&reopened).as_deref(),
        Some(identity.as_str()),
        "the same account"
    );
    let code = block_on(memory_recovery::recovery_code(&reopened))
        .unwrap()
        .expect("the code is kept until the person confirms it");
    assert_eq!(code.words(), words, "the same code");
    let [first, second] = code.challenge();
    block_on(code.confirm([words[first - 1], words[second - 1]])).unwrap();
    drop(code);
    drop(reopened);

    let again = persistent(&folder);
    assert_eq!(
        members::account_identity(&again).as_deref(),
        Some(identity.as_str())
    );
    assert!(
        block_on(memory_recovery::recovery_code(&again))
            .unwrap()
            .is_none(),
        "a confirmed code stays forgotten"
    );
    drop(again);
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn an_account_database_reopened_keeps_its_account_space() {
    let base = scratch("memory-reopen-account-space");
    let folder = base.join("browser");
    let mut account = persistent(&folder);
    assert_eq!(
        unconfirmed(&mut account),
        0,
        "a new account holds no account space yet"
    );
    pair_new(&account, &base.join("first"));
    let created = unconfirmed(&mut account);
    assert!(created > 0, "the first pairing created the account space");
    pair_new(&account, &base.join("second"));
    let added = unconfirmed(&mut account) - created;
    drop(account);

    let mut reopened = persistent(&folder);
    assert_eq!(
        unconfirmed(&mut reopened),
        created + added,
        "the reopened database holds the account space and its records"
    );
    pair_new(&reopened, &base.join("third"));
    assert_eq!(
        unconfirmed(&mut reopened),
        created + 2 * added,
        "a pairing after the reopen adds to the same account space and creates no second one"
    );
    drop(reopened);
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn an_account_database_reopened_pairs_another_device_through_the_relay() {
    let base = scratch("memory-reopen-pair-through-relay");
    let folder = base.join("browser");
    let made = persistent(&folder);
    let identity = members::account_identity(&made).unwrap();
    drop(made);
    let relay = TestRelay::start(Options::new().allow_identity(&identity)).unwrap();

    on_runtime(async {
        let mut account = memory::open_persistent(Place::Folder(&folder), token_relay(relay.url()))
            .await
            .expect("the account database reopens");
        memory_spaces::all_caught_up(&mut account, WAIT)
            .await
            .expect("its one sync connects");
        let other = memory_pairing::open(token_relay(relay.url()))
            .await
            .unwrap();
        let invitation = memory::invitation(&other).await.invitation;
        let wait = memory_pairing::wait_for_pairing(&other, &identity)
            .await
            .expect("the account's mailbox serves the wait");
        memory_pairing::pair_through_relay(&account, &invitation)
            .await
            .expect("the reopened account database pairs through the relay");
        wait.completed().await.expect("the other device is paired");
        assert_eq!(
            members::account_identity(&other).as_deref(),
            Some(identity.as_str())
        );
    });
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_paired_database_whose_account_space_has_not_arrived_reopened_creates_no_account_space() {
    let base = scratch("memory-reopen-paired");
    let account = persistent(&base.join("account"));
    let identity = members::account_identity(&account).unwrap();
    let folder = base.join("browser");
    pair_new(&account, &folder);

    let mut reopened = persistent(&folder);
    assert_eq!(
        members::account_identity(&reopened).as_deref(),
        Some(identity.as_str()),
        "it reopens as a device of the account it was paired into"
    );
    assert!(
        block_on(memory_recovery::recovery_code(&reopened))
            .unwrap()
            .is_none(),
        "a paired database holds no recovery code"
    );
    pair_new(&reopened, &base.join("next"));
    assert_eq!(
        unconfirmed(&mut reopened),
        0,
        "pairing a further device created no account space of its own"
    );
    drop(reopened);
    drop(account);
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_waiting_database_reopened_holds_no_account_and_is_paired_through_the_relay() {
    let base = scratch("memory-reopen-waiting");
    let folder = base.join("browser");
    drop(for_pairing(&folder));
    let reopened = persistent(&folder);
    assert_eq!(
        members::account_identity(&reopened),
        None,
        "it still waits to be paired: no account was created"
    );
    assert!(block_on(memory_recovery::recovery_code(&reopened))
        .unwrap()
        .is_none());
    let invitation = block_on(memory::invitation(&reopened)).invitation;
    drop(reopened);

    let account_folder = base.join("account");
    let made = persistent(&account_folder);
    let identity = members::account_identity(&made).unwrap();
    drop(made);
    let relay = TestRelay::start(Options::new().allow_identity(&identity)).unwrap();
    on_runtime(async {
        let mut account =
            memory::open_persistent(Place::Folder(&account_folder), token_relay(relay.url()))
                .await
                .unwrap();
        memory_spaces::all_caught_up(&mut account, WAIT)
            .await
            .unwrap();
        let waiting = memory::open_persistent(Place::Folder(&folder), token_relay(relay.url()))
            .await
            .unwrap();
        assert_eq!(
            memory::invitation(&waiting).await.invitation,
            invitation,
            "the same member as before the reopen"
        );
        let wait = memory_pairing::wait_for_pairing(&waiting, &identity)
            .await
            .expect("the reopened database waits for the account");
        memory_pairing::pair_through_relay(&account, &invitation)
            .await
            .unwrap();
        wait.completed().await.expect("the wait completes");
        assert_eq!(
            members::account_identity(&waiting).as_deref(),
            Some(identity.as_str())
        );
    });
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn an_account_database_is_refused_for_pairing_and_keeps_what_it_holds() {
    let base = scratch("memory-reopen-refused-for-pairing");
    let folder = base.join("browser");
    let made = persistent(&folder);
    let identity = members::account_identity(&made).unwrap();
    drop(made);

    let refused = block_on(memory_pairing::open_persistent(
        Place::Folder(&folder),
        nowhere(),
    ));
    assert!(
        matches!(refused, Err(InitError::NotForPairing)),
        "a database that created its account is not opened for pairing: {:?}",
        refused.map(|_| ())
    );

    let mut reopened = persistent(&folder);
    assert_eq!(
        members::account_identity(&reopened).as_deref(),
        Some(identity.as_str()),
        "the refusal changed nothing: the same account"
    );
    assert!(
        block_on(memory_recovery::recovery_code(&reopened))
            .unwrap()
            .is_some(),
        "and its recovery code"
    );
    pair_new(&reopened, &base.join("first"));
    assert!(
        unconfirmed(&mut reopened) > 0,
        "and it still creates its account space when it first pairs a device"
    );
    drop(reopened);
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_database_that_recovered_its_account_is_refused_for_pairing() {
    let base = scratch("memory-reopen-recovered-for-pairing");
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

    let refused = block_on(memory_pairing::open_persistent(
        Place::Folder(&folder),
        nowhere(),
    ));
    assert!(
        matches!(refused, Err(InitError::NotForPairing)),
        "{:?}",
        refused.map(|_| ())
    );
    drop(code);
    drop(other);
    fs::remove_dir_all(&base).unwrap();
}

/// `openForPairing` on a pairing database that exists reopens it as it is (NXS-586): the same
/// member, the account it was paired into or none while it waits, and nothing created.
#[test]
fn a_paired_or_waiting_database_reopens_for_pairing_as_it_is() {
    let base = scratch("memory-reopen-pairing-again");
    let account = persistent(&base.join("account"));
    let identity = members::account_identity(&account).unwrap();

    let waiting = base.join("waiting");
    let invitation = block_on(memory::invitation(&for_pairing(&waiting))).invitation;
    let again = for_pairing(&waiting);
    assert_eq!(
        block_on(memory::invitation(&again)).invitation,
        invitation,
        "the same member, not a new one"
    );
    assert_eq!(
        members::account_identity(&again),
        None,
        "still waiting to be paired"
    );
    drop(again);

    let paired = base.join("paired");
    pair_new(&account, &paired);
    let member = block_on(memory::invitation(&persistent(&paired))).invitation;
    let mut again = for_pairing(&paired);
    assert_eq!(
        block_on(memory::invitation(&again)).invitation,
        member,
        "the same member, not a new one"
    );
    assert_eq!(
        members::account_identity(&again).as_deref(),
        Some(identity.as_str()),
        "the account it was paired into"
    );
    assert!(
        block_on(memory_recovery::recovery_code(&again))
            .unwrap()
            .is_none(),
        "a paired database holds no recovery code"
    );
    assert_eq!(
        unconfirmed(&mut again),
        0,
        "reopened for pairing, it wrote nothing"
    );
    drop(again);
    drop(account);
    fs::remove_dir_all(&base).unwrap();
}
