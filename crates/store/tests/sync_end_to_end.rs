//! Sync end to end (RFC 0001, "Sync"; "Creating and finding a space"), against NoCentralDB's
//! in-process test relay (`ncdb_relay_server::local::TestRelay`): a write on one member reaches
//! another after each of them syncs, and a relay that does not allow the space's creator refuses
//! the space, which then stays on the device, and sync says so.

mod common;

use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use common::{block_on, data_dir, keys, scratch};
use ncdb_relay_server::local::{Options, TestRelay};
use nexus_flow_store::data_dir::DataDir;
use nexus_flow_store::device_join;
use nexus_flow_store::model;
use nexus_flow_store::opened;
use nexus_flow_store::space::init;
use nexus_flow_store::sync::{self, SyncError};
use nexus_flow_store::tickets::{self, NewTicket};
use nocentraldb::{Db, OpenOptions};

/// How long a sync against the loopback relay may take before the test fails.
const WAIT: Option<Duration> = Some(Duration::from_secs(30));

/// The account identity of the device in `data`, as a relay's allowlist names it.
fn identity(data: &DataDir) -> String {
    let options = OpenOptions::new(model::LOCK)
        .path(data.device())
        .key_file(data.root().join("device.keys"));
    let db = block_on(Db::open(options)).unwrap();
    db.account().identity().expect("the device has an account")
}

/// A repository whose space the developer's first device created in island mode, and a second
/// device of the same developer, paired into their account, each with a data directory of its
/// own, as two machines have.
struct TwoDevices {
    base: PathBuf,
    repo: PathBuf,
    first: DataDir,
    second: DataDir,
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
        TwoDevices {
            base,
            repo,
            first,
            second,
        }
    }

    /// Sets `relay` on both devices.
    fn relay(&self, relay: &TestRelay) {
        for data in [&self.first, &self.second] {
            sync::set_relay(data, &relay.url().parse().unwrap()).unwrap();
        }
    }

    fn sync(&self, data: &DataDir) -> sync::SyncStatus {
        block_on(sync::sync(&self.repo, data, keys(data), WAIT))
            .unwrap_or_else(|e| panic!("sync failed: {e}"))
    }

    fn cleanup(self) {
        fs::remove_dir_all(&self.base).unwrap();
    }
}

fn ticket(title: &str) -> NewTicket {
    NewTicket {
        kind: "feature".to_owned(),
        title: title.to_owned(),
        description: "Written on the first device".to_owned(),
        ..NewTicket::default()
    }
}

#[test]
fn a_write_on_one_member_reaches_another_after_both_sync() {
    let devices = TwoDevices::new("e2e-write-reaches");
    let relay = TestRelay::start(Options::new().allow_identity(&identity(&devices.first))).unwrap();
    devices.relay(&relay);
    devices.sync(&devices.first);
    devices.sync(&devices.second);

    let opened = block_on(opened::repository(
        &devices.repo,
        &devices.first,
        keys(&devices.first),
    ))
    .unwrap();
    let written = block_on(tickets::create(&opened, ticket("Reaches the other device"))).unwrap();
    drop(opened);
    let first = devices.sync(&devices.first);
    let second = devices.sync(&devices.second);

    assert_eq!(first.unconfirmed, 0, "the relay confirmed the write");
    assert_eq!(second.unconfirmed, 0);
    assert!(second.synced_at.is_some());
    let opened = block_on(opened::repository(
        &devices.repo,
        &devices.second,
        keys(&devices.second),
    ))
    .unwrap();
    let read = block_on(tickets::show(&opened, &written.id))
        .expect("the second device reads the first device's ticket after sync");
    assert_eq!(read.title, "Reaches the other device");
    assert_eq!(read.key, written.key);
    drop(opened);
    devices.cleanup();
}

/// The space id `nexus-flow.toml` in `repo` names.
fn space_of(repo: &std::path::Path) -> String {
    let text = fs::read_to_string(repo.join("nexus-flow.toml")).unwrap();
    let line = text.lines().find(|l| l.starts_with("repository")).unwrap();
    line.split('"').nth(1).unwrap().to_owned()
}

#[test]
fn a_relay_that_refuses_the_creator_leaves_the_space_local_and_sync_and_status_say_so() {
    let base = scratch("e2e-refused");
    let repo = base.join("repo");
    let data = data_dir(&base.join("data"));
    block_on(init(&repo, &data, keys(&data))).unwrap();
    let space = space_of(&repo);
    let file = fs::read(repo.join("nexus-flow.toml")).unwrap();
    let relay = TestRelay::start(Options::new()).unwrap();
    sync::set_relay(&data, &relay.url().parse().unwrap()).unwrap();

    let synced = block_on(sync::sync(&repo, &data, keys(&data), WAIT));
    let status = block_on(sync::status(&repo, &data, keys(&data))).unwrap();

    let refused = match synced {
        Err(SyncError::Refused(refused)) => refused,
        other => panic!("expected the relay's refusal, got {other:?}"),
    };
    assert_eq!(refused.len(), 1, "{refused:?}");
    assert_eq!(refused[0].space.to_string(), space);
    assert_eq!(refused[0].code, "not_allowed");
    assert!(refused[0].changes > 0);
    let text = SyncError::Refused(refused.clone()).to_string();
    assert!(
        text.contains(&space) && text.contains("not_allowed"),
        "{text}"
    );
    // The sync ends once the relay refused the genesis; the space's later changes can be refused
    // after it, before the database closes, so the count can only grow (NXS-587).
    assert_eq!(
        status.refused.len(),
        1,
        "--status reports it off the network"
    );
    assert_eq!(status.refused[0].space, refused[0].space);
    assert_eq!(status.refused[0].code, refused[0].code);
    assert!(
        status.refused[0].changes >= refused[0].changes,
        "{status:?} after {refused:?}"
    );
    assert_eq!(status.synced_at, None, "a refused space never synced");
    assert_eq!(fs::read(repo.join("nexus-flow.toml")).unwrap(), file);
    let opened = block_on(opened::repository(&repo, &data, keys(&data))).unwrap();
    let written = block_on(tickets::create(&opened, ticket("Stays on this device"))).unwrap();
    let read = block_on(tickets::show(&opened, &written.id)).unwrap();
    assert_eq!(
        read.title, "Stays on this device",
        "the space works locally"
    );
    drop(opened);
    fs::remove_dir_all(&base).unwrap();
}
