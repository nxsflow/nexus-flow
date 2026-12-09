//! Sync as a session's member on the seam (RFC 0001, "Sync", "The library seam"; NXS-230):
//! `set_session_relay` sets a running session's own relay, and an engine on that session syncs
//! through it; `set_relay_from_env` and `Engine::sync_status` act as the member `NXS_SESSION`
//! names, as `Engine::open` does. A session that is not running gets no relay, and the error
//! names it.
//!
//! Only the one test that sets `NXS_SESSION` and `NXS_DATA_DIR` reads the environment; the others
//! name everything through `Options`.

mod common;

use std::fs;
use std::net::TcpListener;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use common::{block_on, options, scratch};
use nexus_flow_facade::{
    set_relay_from_env, set_session_relay, Engine, Error, InitError, RelayUrl, SessionId, SyncError,
};
use nexus_flow_store::space::init;

/// A relay that accepts every connection, counts it and never answers.
fn silent_relay() -> (String, Arc<AtomicUsize>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("ws://{}", listener.local_addr().unwrap());
    let connections = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&connections);
    thread::spawn(move || {
        let mut held = Vec::new();
        for stream in listener.incoming().flatten() {
            count.fetch_add(1, Ordering::SeqCst);
            held.push(stream);
        }
    });
    (url, connections)
}

fn connected_within(connections: &AtomicUsize, wait: Duration) -> bool {
    let until = Instant::now() + wait;
    while Instant::now() < until {
        if connections.load(Ordering::SeqCst) > 0 {
            return true;
        }
        thread::sleep(Duration::from_millis(20));
    }
    false
}

#[test]
fn an_engine_on_a_session_syncs_through_the_sessions_own_relay() {
    let base = scratch("engine-sync-session-relay");
    let repo = base.join("repo");
    let setup = options(&base.join("data"));
    block_on(init(&repo, &setup.data, setup.keys.clone())).unwrap();
    let started = block_on(Engine::session_start_with(&repo, setup.clone())).unwrap();
    let (url, connections) = silent_relay();
    let relay: RelayUrl = url.parse().unwrap();

    set_session_relay(&setup, &started.session, &relay).unwrap();
    let device = block_on(Engine::open_with(&repo, setup)).unwrap();
    let mut session = block_on(device.as_session(started.session)).unwrap();
    let waited = block_on(session.sync(Some(Duration::from_secs(1))));

    assert!(
        matches!(waited, Err(Error::Sync(SyncError::TimedOut(_)))),
        "a session with a relay of its own waits on it: {waited:?}"
    );
    assert!(
        connected_within(&connections, Duration::from_secs(10)),
        "the session's engine syncs with the session's relay"
    );
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_session_that_is_not_running_gets_no_relay_and_is_named() {
    let base = scratch("engine-sync-session-not-running");
    let setup = options(&base.join("data"));
    block_on(init(&base.join("repo"), &setup.data, setup.keys.clone())).unwrap();
    let session: SessionId = "0123456789abcdef".parse().unwrap();

    let refused = set_session_relay(
        &setup,
        &session,
        &"wss://relay.example.org".parse().unwrap(),
    );

    match refused {
        Err(Error::Open(e @ InitError::NoSession { .. })) => {
            assert!(e.to_string().contains("0123456789abcdef"), "{e}")
        }
        other => panic!("expected the session to be named as not running: {other:?}"),
    }
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn the_relay_and_status_from_the_environment_are_the_sessions() {
    let base = scratch("engine-sync-session-env");
    let repo = base.join("repo");
    let setup = options(&base.join("data"));
    block_on(init(&repo, &setup.data, setup.keys.clone())).unwrap();
    let started = block_on(Engine::session_start_with(&repo, setup.clone())).unwrap();
    let relay: RelayUrl = "wss://relay.example.org".parse().unwrap();

    std::env::set_var("NXS_DATA_DIR", base.join("data"));
    std::env::set_var("NXS_SESSION", started.session.as_str());
    let set = set_relay_from_env(&relay);
    let status = block_on(Engine::sync_status(&repo));
    std::env::remove_var("NXS_SESSION");
    std::env::remove_var("NXS_DATA_DIR");

    set.unwrap();
    let status = status.unwrap();
    assert_eq!(status.relay, Some(relay));
    let device = block_on(Engine::sync_status_with(&repo, setup)).unwrap();
    assert_eq!(
        device.relay, None,
        "the session's relay was set on the device"
    );
    fs::remove_dir_all(&base).unwrap();
}
