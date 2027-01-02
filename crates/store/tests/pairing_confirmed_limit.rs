//! The limit of a pairing's wait for the relay (NXS-686): a wait that ends before the relay
//! confirmed what the pairing wrote is no error, since the pairing happened. The call succeeds and
//! says how many changes are still unconfirmed; they go out with the device's next sync, and the
//! new device then holds the account's spaces. Its own test binary, since the limit is set for the
//! whole process.

mod common;

use std::path::PathBuf;
use std::time::Duration;

use common::{block_on, data_dir, keys, scratch};
use ncdb_relay_server::local::{Options, TestRelay};
use nexus_flow_store::config::Config;
use nexus_flow_store::data_dir::DataDir;
use nexus_flow_store::device_join;
use nexus_flow_store::id::SpaceId;
use nexus_flow_store::model;
use nexus_flow_store::opened::{self, Opened};
use nexus_flow_store::pairing_confirmed;
use nexus_flow_store::pairing_requests;
use nexus_flow_store::repo_root::RepoRoot;
use nexus_flow_store::space::init;
use nexus_flow_store::sync;
use nexus_flow_store::testing::pairing::Waiting;
use nocentraldb::{Db, OpenOptions};

const WAIT: Option<Duration> = Some(Duration::from_secs(30));

/// How long the new device is given to list a space.
const LISTED: Duration = Duration::from_secs(15);

fn on_runtime<F: std::future::Future>(future: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(future)
}

struct Device {
    base: PathBuf,
    repo: PathBuf,
    data: DataDir,
    relay: TestRelay,
    identity: String,
}

impl Device {
    fn new(test: &str) -> Device {
        let base = scratch(test);
        let repo = base.join("repo");
        let data = data_dir(&base.join("device"));
        block_on(init(&repo, &data, keys(&data))).unwrap();
        let identity = {
            let options = OpenOptions::new(model::LOCK)
                .path(data.device())
                .key_file(data.root().join("device.keys"));
            let db = block_on(Db::open(options)).unwrap();
            db.account().identity().unwrap()
        };
        let relay = TestRelay::start(Options::new().allow_identity(&identity)).unwrap();
        sync::set_relay(&data, &relay.url().parse().unwrap()).unwrap();
        let device = Device {
            base,
            repo,
            data,
            relay,
            identity,
        };
        let mut opened = device.opened();
        on_runtime(pairing_requests::follow(&mut opened, WAIT)).unwrap();
        device
    }
    fn opened(&self) -> Opened {
        block_on(opened::repository(&self.repo, &self.data, keys(&self.data))).unwrap()
    }
    fn repository(&self) -> SpaceId {
        let root = RepoRoot::find(&self.repo).unwrap();
        Config::read(&root).unwrap().repository.parse().unwrap()
    }
}

impl Drop for Device {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.base);
    }
}

#[test]
fn a_pairing_whose_changes_are_not_confirmed_in_time_succeeds_and_says_so() {
    pairing_confirmed::set_within_for_tests(Some(Duration::ZERO));
    let device = Device::new("pairing-confirmed-limit");
    let new = device.base.join("new");
    let waiting = block_on(Waiting::device(&new, &device.relay.url(), &device.identity));
    let paired = {
        let opened = device.opened();
        on_runtime(device_join::pair_through_relay(
            &opened,
            waiting.invitation(),
        ))
        .expect("the pairing succeeds although its changes are not confirmed yet")
    };
    assert!(
        paired.confirmation.unconfirmed > 0,
        "{:?}",
        paired.confirmation
    );
    assert!(!paired.confirmation.confirmed());
    assert!(paired.confirmation.refused.is_empty());
    waiting.outcome().unwrap();

    let mut opened = device.opened();
    on_runtime(sync::wait(&mut opened, WAIT)).expect("the next sync sends them");
    assert!(
        waiting.lists_within(device.repository(), LISTED),
        "then the new device holds the space"
    );
}
