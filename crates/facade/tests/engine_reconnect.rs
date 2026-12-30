//! NXS-667: `Engine::reconnect` drops the relay connection, or the attempt in progress, and
//! connects at once, for a page whose tab became visible again or whose network returned: a
//! connection that died without a close goes unnoticed for a while otherwise. The database stays
//! open. Before the first sync it connects nothing, since the first sync connects.
//! `Engine::sync_state` reads the connection, the member's own changes the relay has not
//! confirmed, and the SDK's sync error, for the whole database: `all_caught_up` and `caught_up`
//! do not wait for the member's own changes, so a page reads `unconfirmed` to know they reached
//! the relay.

mod common;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use common::block_on;
use nexus_flow_facade::{Engine, RelayError, RepositoryOrigin, SyncState};
use nexus_flow_store::testing::relay::Relay;

const WAIT: Duration = Duration::from_secs(30);

fn project() -> RepositoryOrigin {
    RepositoryOrigin {
        host: "github.com".to_owned(),
        org: "nxsflow".to_owned(),
        repo: "reconnect".to_owned(),
    }
}

/// An engine in memory on `relay`, admitted, and how often it asked for the relay's URL: once
/// before each connection.
fn engine_on(relay: &Arc<Relay>) -> (Engine, Arc<AtomicUsize>) {
    let url = relay.url();
    let asked = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&asked);
    let admitting = Arc::clone(relay);
    let engine = block_on(Engine::open_in_memory_with(
        move || {
            counted.fetch_add(1, Ordering::SeqCst);
            std::future::ready(Ok(url.clone()))
        },
        move |identity: String| {
            std::future::ready(
                admitting
                    .admission(&identity)
                    .map_err(|_| RelayError::Unavailable),
            )
        },
    ))
    .unwrap();
    (engine, asked)
}

/// Waits until `until` holds for the engine's sync state, within [`WAIT`].
fn state_until(engine: &Engine, what: &str, until: impl Fn(&SyncState) -> bool) -> SyncState {
    let deadline = Instant::now() + WAIT;
    loop {
        let state = engine.sync_state();
        if until(&state) {
            return state;
        }
        assert!(Instant::now() < deadline, "{what}: {state:?}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn before_the_first_sync_a_reconnect_connects_nothing() {
    let relay = Arc::new(Relay::admitting());
    let (engine, asked) = engine_on(&relay);
    assert_eq!(
        engine.sync_state().connection,
        "paused",
        "{:?}",
        engine.sync_state()
    );
    // The open itself may have asked once: NoCentralDB starts to connect as it opens, before the
    // engine pauses it, and the pause ends that attempt.
    let before = asked.load(Ordering::SeqCst);

    block_on(engine.reconnect());

    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(
        engine.sync_state().connection,
        "paused",
        "{:?}",
        engine.sync_state()
    );
    assert_eq!(
        asked.load(Ordering::SeqCst),
        before,
        "no connection before the first sync"
    );
}

#[test]
fn a_reconnect_after_a_sync_connects_again_and_the_database_stays_open() {
    let relay = Arc::new(Relay::admitting());
    let (mut engine, asked) = engine_on(&relay);
    let space = block_on(engine.create_repository_space(&project())).unwrap();
    block_on(engine.all_caught_up(Some(WAIT))).unwrap();
    state_until(&engine, "connected", |s| s.connection == "connected");
    let before = asked.load(Ordering::SeqCst);

    block_on(engine.reconnect());

    let deadline = Instant::now() + WAIT;
    while asked.load(Ordering::SeqCst) == before {
        assert!(
            Instant::now() < deadline,
            "no new connection after the reconnect"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    state_until(&engine, "connected again", |s| s.connection == "connected");
    block_on(engine.caught_up(space, Some(WAIT))).expect("the space syncs on");
}

#[test]
fn reconnects_one_after_another_without_a_wait_end_connected() {
    let relay = Arc::new(Relay::admitting());
    let (mut engine, _) = engine_on(&relay);
    block_on(engine.create_repository_space(&project())).unwrap();
    block_on(engine.all_caught_up(Some(WAIT))).unwrap();

    for _ in 0..3 {
        block_on(engine.reconnect());
    }

    state_until(&engine, "connected after three", |s| {
        s.connection == "connected"
    });
}

#[test]
fn unconfirmed_counts_the_member_s_own_changes_until_the_relay_confirms_them() {
    let relay = Arc::new(Relay::admitting());
    let (mut engine, _) = engine_on(&relay);
    block_on(engine.create_repository_space(&project())).unwrap();
    let written = engine.sync_state();
    assert!(
        written.unconfirmed > 0,
        "its own changes, not sent yet: {written:?}"
    );
    assert_eq!(written.error, None, "{written:?}");

    block_on(engine.all_caught_up(Some(WAIT))).unwrap();

    let confirmed = state_until(&engine, "every change confirmed", |s| s.unconfirmed == 0);
    assert_eq!(confirmed.connection, "connected", "{confirmed:?}");
}
