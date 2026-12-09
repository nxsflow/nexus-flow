//! NXS-406: a write waits for another open of the same database instead of failing. Two `nxs`
//! processes of one device open its database side by side, such as `nxs request watch`, which
//! keeps it open and syncing, and an `nxs request comment` in a second terminal. NoCentralDB's
//! write transactions are deferred: one that has read when the other connection commits gets
//! "database is locked" from SQLite at once, whatever the busy timeout. The store's write path
//! takes that refusal as "try again" and writes the change once the other connection is done.

mod common;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;

use common::{block_on, data_dir, keys, scratch};
use nexus_flow_store::id::SpaceId;
use nexus_flow_store::opened::{self, Opened};
use nexus_flow_store::space::init;
use nocentraldb::Value;

/// How many writes the second open makes while the first one writes on.
const WRITES: usize = 200;

/// Creates the ticket `key` in `space` through `opened`, and returns why the write failed.
fn create(opened: &Opened, space: &SpaceId, key: &str) -> Option<String> {
    block_on(opened.write(space, |w| {
        w.create(
            "ticketsTicket",
            [("key", Value::from(key)), ("type", Value::from("chore"))],
        )
        .map(drop)
    }))
    .err()
    .map(|e| e.to_string())
}

#[test]
fn a_write_succeeds_while_another_open_of_the_database_writes() {
    let base = scratch("concurrent-write");
    let data = data_dir(&base.join("data"));
    let repo = base.join("repo");
    let space = block_on(init(&repo, &data, keys(&data))).unwrap().space;
    let space = space.parse().unwrap();
    let busy = block_on(opened::repository(&repo, &data, keys(&data))).unwrap();
    let here = block_on(opened::repository(&repo, &data, keys(&data))).unwrap();

    let done = Arc::new(AtomicBool::new(false));
    let other = {
        let done = done.clone();
        thread::spawn(move || {
            let mut failed = Vec::new();
            let mut n = 0;
            while !done.load(Ordering::Relaxed) {
                n += 1;
                failed.extend(create(&busy, &space, &format!("busy.{n}")));
            }
            failed
        })
    };

    let failed: Vec<String> = (0..WRITES)
        .filter_map(|n| create(&here, &space, &format!("here.{n}")))
        .collect();
    done.store(true, Ordering::Relaxed);
    let failed_there = other.join().unwrap();

    assert_eq!(
        failed,
        Vec::<String>::new(),
        "writes failed beside a writing open"
    );
    assert_eq!(
        failed_there,
        Vec::<String>::new(),
        "the other open's writes failed"
    );
    std::fs::remove_dir_all(&base).unwrap();
}
