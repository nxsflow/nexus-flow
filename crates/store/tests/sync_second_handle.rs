//! `nxs sync` confirms every change although another handle of the same database confirmed some
//! of them while it opened (NXS-317). NoCentralDB's SDK then keeps counting them as unconfirmed on
//! the new handle (NXS-320, `sync_stale_count.rs`); the wait reopens the database once it sees
//! that, and the reopened database counts what the relay holds.

mod common;

use std::time::Duration;

use common::{block_on, data_dir, keys, scratch};
use ncdb_relay_server::local::{Options, TestRelay};
use nexus_flow_store::data_dir::DataDir;
use nexus_flow_store::model;
use nexus_flow_store::opened;
use nexus_flow_store::space::init;
use nexus_flow_store::sync;
use nocentraldb::{Db, OpenOptions};

/// How many times the other handle writes and `sync` opens.
const ROUNDS: usize = 3;

/// The account identity of the device in `data`, as a relay's allowlist names it.
fn identity(data: &DataDir) -> String {
    let options = OpenOptions::new(model::LOCK)
        .path(data.device())
        .key_file(data.root().join("device.keys"));
    let db = block_on(Db::open(options)).unwrap();
    db.account().identity().expect("the device has an account")
}

#[test]
fn sync_confirms_every_change_while_another_handle_of_the_database_syncs() {
    let base = scratch("sync-second-handle");
    let repo = base.join("repo");
    let data = data_dir(&base.join("data"));
    block_on(init(&repo, &data, keys(&data))).unwrap();
    let relay =
        TestRelay::start(Options::new().allow_identity(&identity(&data)).admit_any()).unwrap();
    sync::set_relay(&data, &relay.url().parse().unwrap()).unwrap();
    let wait = Some(Duration::from_secs(10));
    block_on(sync::sync(&repo, &data, keys(&data), wait)).expect("the first sync");

    // The other handle stays open and syncing, as `nxs member add`'s database does while its
    // push is answered after the command returned. Each round it creates a space, whose push
    // takes a few answers of the relay, so that `sync` opens while it is answered.
    let other = block_on(Db::open(
        OpenOptions::new(model::LOCK)
            .path(data.device())
            .key_file(data.root().join("device.keys"))
            .admission(relay.admissions())
            .relay(&relay.url()),
    ))
    .unwrap();
    for round in 0..ROUNDS {
        block_on(other.spaces().create()).unwrap();
        let synced = block_on(sync::sync(&repo, &data, keys(&data), wait))
            .unwrap_or_else(|e| panic!("round {round}: {e}"));
        assert_eq!(synced.unconfirmed, 0, "round {round}");
    }
    drop(other);
    std::fs::remove_dir_all(&base).unwrap();
}
