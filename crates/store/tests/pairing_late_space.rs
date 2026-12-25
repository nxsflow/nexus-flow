//! The test browser that pairs a new device into the person's account (`testing::pairing`,
//! `AccountDevice`, as the connect page does with `join=nxs`) adds it to every space of the
//! account, also to one it has not synced yet (NXS-627). The SDK adds the new device to the spaces
//! the pairing device holds when it pairs; a space made after the browser last synced reaches the
//! new device only once the browser holds it. The browser therefore catches up before it pairs,
//! so `nxs sync`'s setup sees every space of the account, and its menu of two spaces does not hang
//! on how fast the browser folds the second one.
//!
//! A hold in front of the relay keeps the late space from the browser for a while
//! (`testing::hold`).

mod common;

use std::fs;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use common::{block_on, data_dir, keys, scratch};
use ncdb_relay_server::local::{Options, TestRelay};
use nexus_flow_store::config::Config;
use nexus_flow_store::data_dir::DataDir;
use nexus_flow_store::id::SpaceId;
use nexus_flow_store::memory_pairing;
use nexus_flow_store::model;
use nexus_flow_store::opened::{self, Opened};
use nexus_flow_store::pairing_requests;
use nexus_flow_store::repo_root::RepoRoot;
use nexus_flow_store::space::init;
use nexus_flow_store::sync;
use nexus_flow_store::testing::hold::Hold;
use nexus_flow_store::testing::pairing::{AccountDevice, Waiting};
use nocentraldb::{Db, OpenOptions};

const WAIT: Option<Duration> = Some(Duration::from_secs(30));

/// How long the hold keeps the late space from the browser once the browser asked for it: far
/// longer than a pairing takes, so a browser that pairs without it pairs while it is held.
const HELD: Duration = Duration::from_secs(3);

/// How long the new device is given to list the late space.
const LISTED: Duration = Duration::from_secs(15);

/// The SDK's waits read Tokio's timers, so they run on a runtime of their own.
fn on_runtime<F: std::future::Future>(future: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(future)
}

/// The repository space `nexus-flow.toml` names in the checkout `repo`.
fn named(repo: &std::path::Path) -> SpaceId {
    let root = RepoRoot::find(repo).unwrap();
    Config::read(&root).unwrap().repository.parse().unwrap()
}

fn first(repo: &std::path::Path, data: &DataDir) -> Opened {
    block_on(opened::repository(repo, data, keys(data))).unwrap()
}

#[test]
fn a_browser_adds_the_new_device_to_a_space_it_has_not_synced_yet() {
    let base = scratch("pairing-late-space");
    let data = data_dir(&base.join("first"));
    let repo = base.join("repo");
    block_on(init(&repo, &data, keys(&data))).unwrap();
    let identity = {
        let options = OpenOptions::new(model::LOCK)
            .path(data.device())
            .key_file(data.root().join("device.keys"));
        let db = block_on(Db::open(options)).unwrap();
        db.account().identity().expect("the device has an account")
    };
    let relay = TestRelay::start(Options::new().allow_identity(&identity)).unwrap();
    sync::set_relay(&data, &relay.url().parse().unwrap()).unwrap();

    // The browser is paired into the account, and closes.
    let browser = base.join("browser");
    {
        let mut first = first(&repo, &data);
        on_runtime(pairing_requests::follow(&mut first, WAIT)).unwrap();
        let waiting = block_on(Waiting::device(&browser, &relay.url(), &identity));
        on_runtime(memory_pairing::pair_through_relay(
            &first,
            waiting.invitation(),
        ))
        .unwrap();
        waiting.outcome().unwrap();
        block_on(sync::wait(&mut first, WAIT)).unwrap();
    }

    // A second space of the account, made while the browser is closed: the first device adds the
    // browser to it, and the relay confirmed that.
    let late_repo = base.join("late");
    fs::create_dir_all(&late_repo).unwrap();
    block_on(init(&late_repo, &data, keys(&data))).unwrap();
    let late = named(&late_repo);
    {
        let mut opened = first(&late_repo, &data);
        block_on(sync::wait(&mut opened, WAIT)).unwrap();
    }

    // The browser opens again behind a hold that keeps the late space from it for a while.
    let hold = Arc::new(Hold::start(&relay.url()));
    hold.hold_only(&[late]);
    let releasing = Arc::clone(&hold);
    let release = thread::spawn(move || {
        assert!(
            releasing.holds_within(WAIT.unwrap()),
            "the browser asks for the late space"
        );
        thread::sleep(HELD);
        releasing.release();
    });
    let new_device = base.join("new");
    let waiting = block_on(Waiting::device(&new_device, &relay.url(), &identity));
    {
        let account = block_on(AccountDevice::open(&browser, &hold.url()));
        account.pair(waiting.invitation()).unwrap();
    }
    waiting.outcome().unwrap();
    release.join().unwrap();

    assert!(
        waiting.lists_within(late, LISTED),
        "the new device is added to the space the browser had not synced"
    );
    assert!(waiting.lists_within(named(&repo), LISTED));
    let _ = fs::remove_dir_all(&base);
}
