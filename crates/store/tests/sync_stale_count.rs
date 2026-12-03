//! A database opened while another handle of the same files syncs ends with nothing unconfirmed
//! (NXS-317).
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

/// How many times D writes and E opens.
const ROUNDS: usize = 5;

#[test]
fn a_database_opened_while_another_handle_syncs_ends_with_nothing_unconfirmed() {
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
        let synced = within(Duration::from_secs(5), || {
            let status = e.sync().current();
            status.connection == Connection::Connected && status.unconfirmed == 0
        });
        if !synced {
            stalled.push((round, e.sync().current()));
        }
    }
    assert!(stalled.is_empty(), "rounds that stalled: {stalled:?}");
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
