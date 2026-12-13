//! What NoCentralDB's SDK does today to a database opened while another handle of the same files
//! syncs (NXS-317): it keeps counting changes as unconfirmed that the relay confirmed. This test
//! pins that behaviour; NXS-320 asks NoCentralDB to fix it. Once a pin move brings the fix, this
//! test fails: flip it to assert that nothing stays unconfirmed, and remove the reopen in
//! `nexus_flow_store::sync::wait` that works around it.
//!
//! `Db::open` reads the log, with each change's count as unconfirmed, before it reads the relay
//! cursors to start syncing. When the other handle's push is confirmed in between, the new handle
//! counts the changes as unconfirmed, but its cursor is already past them and its push reads no
//! unconfirmed row: no pull and no push corrects the count, so `unconfirmed` stays above 0 on a
//! connected database until it is opened again. That is what made `nxs sync` time out after
//! `nxs member add` in #336's setup: `member add`'s database confirmed its push while `sync`
//! opened.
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

/// How many times D writes and E opens, at most: the test stops at the first round that stalls.
/// The race sits inside `Db::open`, between its read of the log and its read of the cursors, and
/// NoCentralDB gives no hook to hold it, so the test provokes it round after round. Under
/// NoCentralDB 0.5.0-beta.2 a round stalls with probability about 0.15 in the release profile on
/// Linux (NXS-473: 20 runs, the first stall in rounds 0 to 16) and about 0.18 in the debug one.
/// 200 rounds all miss with probability about 0.85^200 = 8e-15; a run that stalls stops long
/// before. 20 rounds, the number before NXS-473, missed in about 4% of runs.
const ROUNDS: usize = 200;

#[test]
fn a_database_opened_while_another_handle_syncs_keeps_counting_confirmed_changes() {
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
    // Which round stalls first varies from run to run; one is enough to pin it, and NXS-320's
    // fix makes none stall.
    assert!(!stalled.is_empty(), "no round stalled: NXS-320 is fixed");
    assert!(stalled.iter().all(|(_, status)| {
        status.connection == Connection::Connected && status.unconfirmed > 0
    }));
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
