//! NXS-692: a device's `nxs sync` returns only once it holds the factory space the repository
//! space names, when the device is one of its members. A second device of the developer who made
//! the repository learns of the factory space in the sync that brings the repository space; a sync
//! that returned before it held the factory space left the next `nxs factory edit`, `show` or
//! `history` with factory_space_not_held.
//!
//! A hold in front of the relay keeps the factory space from the second device for a while
//! (`testing::hold`), longer than the repository space takes.

mod common;

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use common::{block_on, data_dir, keys, scratch};
use ncdb_relay_server::local::{Options, TestRelay};
use nexus_flow_store::data_dir::DataDir;
use nexus_flow_store::device_join;
use nexus_flow_store::factory::{read, record};
use nexus_flow_store::id::SpaceId;
use nexus_flow_store::model;
use nexus_flow_store::opened;
use nexus_flow_store::space::init;
use nexus_flow_store::sync;
use nexus_flow_store::testing::factory::write_text;
use nexus_flow_store::testing::hold::Hold;
use nocentraldb::{Db, OpenOptions};

const WAIT: Option<Duration> = Some(Duration::from_secs(30));

/// How long the hold keeps the factory space from the second device once it asked for it: far
/// longer than the repository space takes to reach it.
const HELD: Duration = Duration::from_secs(3);

const CONFIG: &str = "# Config\n\nThe values.\n";

fn identity(data: &DataDir) -> String {
    let options = OpenOptions::new(model::LOCK)
        .path(data.device())
        .key_file(data.root().join("device.keys"));
    let db = block_on(Db::open(options)).unwrap();
    db.account().identity().expect("the device has an account")
}

/// Two devices of one developer on one repository: the first syncs with the relay directly, the
/// second through a hold.
struct TwoDevices {
    base: PathBuf,
    repo: PathBuf,
    first: DataDir,
    second: DataDir,
    hold: Arc<Hold>,
    _relay: TestRelay,
}

impl TwoDevices {
    fn new(test: &str) -> TwoDevices {
        let base = scratch(test);
        let repo = base.join("repo");
        let first = data_dir(&base.join("first"));
        let second = data_dir(&base.join("second"));
        block_on(init(&repo, &first, keys(&first))).unwrap();
        let requested = block_on(device_join::request(&repo, &second, keys(&second))).unwrap();
        let opened = block_on(opened::repository(&repo, &first, keys(&first))).unwrap();
        let paired = block_on(device_join::pair(&opened, &requested.invitation)).unwrap();
        drop(opened);
        block_on(device_join::complete(
            &repo,
            &second,
            keys(&second),
            &paired.answer,
        ))
        .unwrap();
        let relay = TestRelay::start(Options::new().allow_identity(&identity(&first))).unwrap();
        let hold = Arc::new(Hold::start(&relay.url()));
        sync::set_relay(&first, &relay.url().parse().unwrap()).unwrap();
        sync::set_relay(&second, &hold.url().parse().unwrap()).unwrap();
        TwoDevices {
            base,
            repo,
            first,
            second,
            hold,
            _relay: relay,
        }
    }

    fn sync(&self, data: &DataDir) {
        block_on(sync::sync(&self.repo, data, keys(data), WAIT))
            .unwrap_or_else(|e| panic!("sync failed: {e}"));
    }

    /// The factory space the repository space names, on the first device, with CONFIG written.
    fn factory_with_config(&self) -> SpaceId {
        let data = &self.first;
        let opened = block_on(opened::repository(&self.repo, data, keys(data))).unwrap();
        let space = block_on(record::read(&opened)).unwrap().unwrap();
        drop(opened);
        let factory = block_on(opened::space(space, None, data, keys(data))).unwrap();
        block_on(write_text(
            &factory,
            &space,
            "config",
            CONFIG,
            "2026-12-31T10:00:00Z",
        ));
        space
    }

    fn text(&self, data: &DataDir) -> Result<String, read::ReadError> {
        let opened = block_on(opened::repository(&self.repo, data, keys(data))).unwrap();
        block_on(read::part(&opened, "config", None)).map(|part| part.markdown)
    }
}

impl Drop for TwoDevices {
    fn drop(&mut self) {
        self.hold.release();
        let _ = fs::remove_dir_all(&self.base);
    }
}

#[test]
fn a_second_device_s_sync_returns_once_it_holds_the_factory_space() {
    let devices = TwoDevices::new("sync-factory-space");
    let factory = devices.factory_with_config();
    devices.sync(&devices.first);

    devices.hold.hold_only(&[factory]);
    let hold = Arc::clone(&devices.hold);
    let releasing = thread::spawn(move || {
        let held = hold.holds_within(Duration::from_secs(20));
        thread::sleep(HELD);
        hold.release();
        held
    });
    devices.sync(&devices.second);
    let text = devices.text(&devices.second);
    assert!(
        releasing.join().unwrap(),
        "the hold kept the factory space from the second device"
    );
    assert_eq!(
        text.expect("the second device holds the factory space once its sync returned"),
        CONFIG
    );
}
