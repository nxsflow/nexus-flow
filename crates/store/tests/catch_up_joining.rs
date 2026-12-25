//! A device paired into the person's account while it is still joining the account space
//! (NXS-621): the relay names the account space to the new device at once, but until the device
//! holds a key that opens its genesis, NoCentralDB lists it as joining, with no model, beside the
//! app spaces it joins. The account space is of another model, so a space opened by id while it
//! was joining fails as `SpaceOfAnotherModel` once it opens.
//!
//! - `space_merge::catch_up` opens only the spaces of nexus-flow's model, and keeps waiting while a
//!   listed space is still joining.
//! - An open space that turns out to be of another model is closed, not an error, both when sync
//!   looks again for the open spaces it did not hold and when a space is opened by id.
//! - A browser database's `memory_spaces::all_caught_up` opens only the spaces of nexus-flow's
//!   model, and waits for a joining one without opening it.
//!
//! A hold in front of the relay keeps the new device joining the account space for as long as a
//! test needs (`testing::hold`).

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use common::{block_on, data_dir, keys, scratch};
use ncdb_relay_server::local::{Options, TestRelay};
use nexus_flow_store::config::Config;
use nexus_flow_store::data_dir::DataDir;
use nexus_flow_store::device_join;
use nexus_flow_store::factory::record;
use nexus_flow_store::id::SpaceId;
use nexus_flow_store::memory::{self, CaughtUpError};
use nexus_flow_store::memory_pairing;
use nexus_flow_store::memory_spaces;
use nexus_flow_store::model;
use nexus_flow_store::opened::{self, Opened};
use nexus_flow_store::pairing_requests;
use nexus_flow_store::repo_root::RepoRoot;
use nexus_flow_store::space::init;
use nexus_flow_store::space_merge::{self, MergeError};
use nexus_flow_store::sync::{self, SyncError};
use nexus_flow_store::testing::hold::Hold;
use nexus_flow_store::token_relay::{RelayError, TokenRelay};
use nocentraldb::{Db, OpenOptions};

const WAIT: Option<Duration> = Some(Duration::from_secs(30));

/// A wait that ends while the hold still keeps the account space back: many times the quarter
/// second a catch-up looks again.
const JOINING: Option<Duration> = Some(Duration::from_secs(2));

/// The SDK's waits read Tokio's timers, so they run on a runtime of their own.
fn on_runtime<F: std::future::Future>(future: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(future)
}

fn token_relay(url: String) -> TokenRelay {
    TokenRelay::new(
        move || {
            let url = url.clone();
            async move { Ok(url) }
        },
        |_identity| async { Err(RelayError::Unavailable) },
    )
}

/// The person's first device, whose `nxs init` made the repository space and, with it, the
/// account space; it syncs through the relay directly. A hold in front of the same relay holds
/// what a new device asks about any space but the repository space and its factory space.
struct Account {
    base: PathBuf,
    repo: PathBuf,
    first: DataDir,
    identity: String,
    repository: SpaceId,
    relay: TestRelay,
    hold: Arc<Hold>,
}

impl Account {
    fn new(test: &str) -> Account {
        let base = scratch(test);
        let repo = base.join("repo");
        let first = data_dir(&base.join("first"));
        block_on(init(&repo, &first, keys(&first))).unwrap();
        let identity = {
            let options = OpenOptions::new(model::LOCK)
                .path(first.device())
                .key_file(first.root().join("device.keys"));
            let db = block_on(Db::open(options)).unwrap();
            db.account().identity().expect("the device has an account")
        };
        let relay = TestRelay::start(Options::new().allow_identity(&identity)).unwrap();
        sync::set_relay(&first, &relay.url().parse().unwrap()).unwrap();
        let root = RepoRoot::find(&repo).unwrap();
        let repository = Config::read(&root).unwrap().repository.parse().unwrap();
        let factory = {
            let opened = block_on(opened::repository(&repo, &first, keys(&first))).unwrap();
            block_on(record::read(&opened))
                .unwrap()
                .expect("init made the repository's factory space")
        };
        let hold = Arc::new(Hold::start(&relay.url()));
        hold.hold_all_but(&[repository, factory]);
        Account {
            base,
            repo,
            first,
            identity,
            repository,
            relay,
            hold,
        }
    }

    fn first(&self) -> Opened {
        block_on(opened::repository(
            &self.repo,
            &self.first,
            keys(&self.first),
        ))
        .unwrap()
    }

    /// A second device, paired into the account and syncing through the hold, open on the
    /// repository: what `nxs sync` on a second copy catches up with.
    fn second(&self) -> Opened {
        let second = data_dir(&self.base.join("second"));
        let requested = block_on(device_join::request(&self.repo, &second, keys(&second))).unwrap();
        let mut first = self.first();
        let paired = block_on(device_join::pair(&first, &requested.invitation)).unwrap();
        block_on(sync::wait(&mut first, WAIT)).unwrap();
        drop(first);
        sync::set_relay(&second, &self.hold.url().parse().unwrap()).unwrap();
        block_on(device_join::complete(
            &self.repo,
            &second,
            keys(&second),
            &paired.answer,
        ))
        .unwrap();
        block_on(opened::repository(&self.repo, &second, keys(&second))).unwrap()
    }

    /// The account space, once the new device asked the hold for it: from then on the device
    /// lists it as joining, until the hold is released.
    fn joining(&self) -> SpaceId {
        assert!(
            self.hold.holds_within(WAIT.unwrap()),
            "the new device asks for the account space"
        );
        let held = self.hold.held_spaces();
        assert_eq!(held.len(), 1, "only the account space is held: {held:?}");
        assert_ne!(held[0], self.repository);
        held[0]
    }
}

impl Drop for Account {
    fn drop(&mut self) {
        let _ = &self.relay;
        let _ = fs::remove_dir_all(&self.base);
    }
}

fn cleanup(base: &Path) {
    let _ = fs::remove_dir_all(base);
}

#[test]
fn a_catch_up_waits_for_a_joining_account_space_and_never_opens_it() {
    let account = Account::new("catch-up-joining");
    let mut second = account.second();
    let space = account.joining();

    let waited = block_on(space_merge::catch_up(&mut second, JOINING));
    assert!(
        matches!(waited, Err(MergeError::Sync(SyncError::TimedOut(_)))),
        "a catch-up keeps waiting while a space is joining: {waited:?}"
    );
    assert_eq!(second.held(&space), None, "a joining space is not opened");

    account.hold.release();
    block_on(space_merge::catch_up(&mut second, WAIT))
        .expect("the catch-up ends once the account space opened, and does not fail");
    assert_eq!(second.held(&account.repository), Some(true));
    assert_eq!(
        second.held(&space),
        None,
        "the account space is of another model, and never opened"
    );
    cleanup(&account.base);
}

#[test]
fn an_open_space_of_another_model_is_closed_instead_of_failing() {
    let account = Account::new("catch-up-another-model");
    let mut second = account.second();
    let space = account.joining();

    block_on(memory_spaces::read_from(&mut second, space)).unwrap();
    assert_eq!(
        second.held(&space),
        Some(false),
        "a joining space opened by id is not held yet"
    );
    account.hold.release();
    block_on(sync::wait(&mut second, WAIT))
        .expect("a sync that finds the open space of another model closes it");
    assert_eq!(second.held(&space), None);

    block_on(memory_spaces::read_from(&mut second, space))
        .expect("a space of another model opened by id is not opened");
    assert_eq!(second.held(&space), None);
    cleanup(&account.base);
}

#[test]
fn a_browser_waits_for_a_joining_account_space_and_never_opens_it() {
    let account = Account::new("caught-up-joining");
    let mut first = account.first();
    on_runtime(pairing_requests::follow(&mut first, WAIT)).unwrap();
    let mut browser = block_on(memory_pairing::open(token_relay(account.hold.url()))).unwrap();
    let invitation = block_on(memory::invitation(&browser)).invitation;
    on_runtime(async {
        let wait = memory_pairing::wait_for_pairing(&browser, &account.identity)
            .await
            .unwrap();
        memory_pairing::pair_through_relay(&first, &invitation)
            .await
            .unwrap();
        wait.completed().await.unwrap();
    });
    // The pairing added the browser to the repository space; that reaches it only once the relay
    // confirmed it.
    block_on(sync::wait(&mut first, WAIT)).unwrap();
    drop(first);
    let space = account.joining();

    match block_on(memory_spaces::all_caught_up(&mut browser, JOINING)) {
        Err(CaughtUpError::TimedOut(behind)) => assert!(
            behind.spaces.iter().any(|s| s.space == space && !s.held),
            "the browser waits for the joining space: {behind:?}"
        ),
        other => panic!("the browser keeps waiting while a space is joining: {other:?}"),
    }
    assert_eq!(browser.held(&space), None, "a joining space is not opened");

    account.hold.release();
    block_on(memory_spaces::all_caught_up(&mut browser, WAIT))
        .expect("the browser is caught up once the account space opened, and does not fail");
    assert_eq!(browser.held(&account.repository), Some(true));
    assert_eq!(
        browser.held(&space),
        None,
        "the account space is of another model, and never opened"
    );
    cleanup(&account.base);
}
