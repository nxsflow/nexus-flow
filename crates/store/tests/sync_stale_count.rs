//! A database opened while another handle of the same files syncs counts the changes the relay
//! confirmed (NXS-317, NXS-320). Up to NoCentralDB 0.5.0-beta.2 it did not: `Db::open` read the
//! log, with each change's count as unconfirmed, before it read the relay cursors, so a push of
//! the other handle confirmed in between stayed counted as unconfirmed on a connected database
//! until it was opened again. That made `nxs sync` time out after `nxs member add` in #336's setup,
//! and this test pinned it. NoCentralDB 0.6.0-beta.1 reads the answers another handle recorded
//! (NOC-913, NOC-921), so the test now asserts that no round stalls (NXS-502). The reopen in
//! `nexus_flow_store::sync::wait` that worked around it can go in a change of its own.
//!
//! The test drives the NoCentralDB SDK alone, with its test relay: handle D stays open and
//! syncing, writes, and handle E opens at once.

mod common;

use std::thread;
use std::time::{Duration, Instant};

use common::{block_on, scratch};
use ncdb_relay_server::local::{Options, TestRelay};
use nexus_flow_store::model::LOCK;
use nocentraldb::{Connection, Db, OpenOptions};

/// How many times D writes and E opens. The race sat inside `Db::open`, between its read of the
/// log and its read of the cursors, and NoCentralDB gives no hook to hold it, so the test provokes
/// it round after round. Under NoCentralDB 0.5.0-beta.2 a round stalled with probability about
/// 0.15 in the release profile on Linux and about 0.18 in the debug one (NXS-473), so 200 rounds
/// without a stall would have happened with probability about 8e-15.
const ROUNDS: usize = 200;

#[test]
fn a_database_opened_while_another_handle_syncs_counts_the_changes_the_relay_confirmed() {
    let base = scratch("sync-stale-count");
    let relay = TestRelay::start(Options::new().admit_any()).unwrap();
    let open = || {
        block_on(Db::open(
            OpenOptions::new(LOCK)
                .path(base.join("db"))
                .key_file(base.join("member.key"))
                .admission(relay.admissions())
                .relay(&relay.url()),
        ))
        .unwrap()
    };
    let d = open();
    assert!(within(Duration::from_secs(10), || {
        d.sync().current().connection == Connection::Connected
    }));
    let mut stalled = Vec::new();
    for round in 0..ROUNDS {
        block_on(d.spaces().create()).unwrap();
        let e = open();
        let synced = within(Duration::from_secs(3), || {
            let status = e.sync().current();
            status.connection == Connection::Connected && status.unconfirmed == 0
        });
        if !synced {
            stalled.push((round, e.sync().current()));
            break;
        }
    }
    assert!(stalled.is_empty(), "a round stalled: {stalled:?}");
}

/// Waits up to `wait` for `done`, polling.
fn within(wait: Duration, mut done: impl FnMut() -> bool) -> bool {
    let until = Instant::now() + wait;
    while Instant::now() < until {
        if done() {
            return true;
        }
        thread::sleep(Duration::from_millis(20));
    }
    done()
}
