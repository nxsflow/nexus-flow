//! A session's member has a relay setting of its own (RFC 0001, "Sync", **One relay per member
//! database.**; NXS-230): `nxs sync --relay` run as a session sets the relay of that session's
//! member, in `member.toml` in its folder, never in the device's `device.toml`. A session's
//! database opens on that relay and waits on it, and its status reports it; the device's relay is
//! never the session's.
//!
//! The relays here are TCP listeners that count connections and never answer;
//! `sync_session_relay.rs` syncs a session through NoCentralDB's test relay.

mod common;

use std::fs;
use std::net::TcpListener;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use common::{block_on, data_dir, keys, scratch};
use nexus_flow_store::data_dir::DataDir;
use nexus_flow_store::device::DeviceSettings;
use nexus_flow_store::id::SessionId;
use nexus_flow_store::member_select::{RunAs, SessionFiles};
use nexus_flow_store::opened;
use nexus_flow_store::session;
use nexus_flow_store::space::{init, InitError};
use nexus_flow_store::sync::{self, SyncError};

/// A relay that accepts every connection, counts it and never answers.
struct SilentRelay {
    url: String,
    connections: Arc<AtomicUsize>,
}

impl SilentRelay {
    fn start() -> SilentRelay {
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
        SilentRelay { url, connections }
    }

    fn connections(&self) -> usize {
        self.connections.load(Ordering::SeqCst)
    }

    fn connected_within(&self, wait: Duration) -> bool {
        let until = Instant::now() + wait;
        while Instant::now() < until {
            if self.connections() > 0 {
                return true;
            }
            thread::sleep(Duration::from_millis(20));
        }
        false
    }
}

/// A repository given its space by the device, and a role session started in the same data
/// directory.
fn repository_with_session(base: &Path) -> (DataDir, SessionId) {
    let data = data_dir(&base.join("data"));
    block_on(init(&base.join("repo"), &data, keys(&data))).unwrap();
    let started = block_on(session::start(&base.join("repo"), &data)).unwrap();
    (data, started.session)
}

#[test]
fn a_sessions_relay_is_written_into_its_own_folder_and_not_the_devices_settings() {
    let base = scratch("session-relay-own-file");
    let (data, session) = repository_with_session(&base);

    sync::set_session_relay(&data, &session, &"wss://relay.example.org".parse().unwrap())
        .unwrap();

    let files = SessionFiles::of(&data, &session);
    let text = fs::read_to_string(&files.settings).expect("the session's member.toml");
    assert!(text.contains("wss://relay.example.org"), "{text}");
    assert_eq!(files.settings, files.folder.join("member.toml"));
    assert_eq!(
        DeviceSettings::read(&data).unwrap().relay,
        None,
        "the session's relay is not the device's"
    );
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_session_that_is_not_running_gets_no_relay_and_nothing_is_created() {
    let base = scratch("session-relay-not-running");
    let data = data_dir(&base.join("data"));
    block_on(init(&base.join("repo"), &data, keys(&data))).unwrap();
    let session: SessionId = "0123456789abcdef".parse().unwrap();

    let refused =
        sync::set_session_relay(&data, &session, &"wss://relay.example.org".parse().unwrap());

    match refused {
        Err(InitError::NoSession { session: named, .. }) => assert_eq!(named, session),
        other => panic!("expected NoSession, got {other:?}"),
    }
    assert!(!SessionFiles::of(&data, &session).folder.exists());
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_session_opens_on_its_own_relay_and_waits_on_it_never_on_the_devices() {
    let base = scratch("session-relay-opens");
    let (data, session) = repository_with_session(&base);
    let device_relay = SilentRelay::start();
    let session_relay = SilentRelay::start();
    sync::set_relay(&data, &device_relay.url.parse().unwrap()).unwrap();
    sync::set_session_relay(&data, &session, &session_relay.url.parse().unwrap()).unwrap();

    let mut opened = block_on(opened::repository_as(
        &base.join("repo"),
        &data,
        RunAs::Session(session),
    ))
    .unwrap();
    let waited = block_on(sync::wait(&mut opened, Some(Duration::from_secs(1))));
    let status = block_on(sync::report(&opened)).unwrap();

    assert!(
        matches!(waited, Err(SyncError::TimedOut(_))),
        "a session with a relay waits on it: {waited:?}"
    );
    assert_eq!(
        status.relay.map(|r| r.to_string()),
        Some(session_relay.url.clone())
    );
    assert!(
        session_relay.connected_within(Duration::from_secs(10)),
        "the session's database syncs with the session's relay"
    );
    assert_eq!(device_relay.connections(), 0, "the device's relay was reached");
    drop(opened);
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_sessions_status_reports_its_relay_off_the_network() {
    let base = scratch("session-relay-status");
    let (data, session) = repository_with_session(&base);
    let relay = SilentRelay::start();
    sync::set_session_relay(&data, &session, &relay.url.parse().unwrap()).unwrap();

    let status =
        block_on(sync::status_as(&base.join("repo"), &data, RunAs::Session(session))).unwrap();

    assert_eq!(status.relay.map(|r| r.to_string()), Some(relay.url.clone()));
    assert_eq!(status.synced_at, None);
    assert!(
        !data.device().exists(),
        "the status of a session opened the device's database"
    );
    thread::sleep(Duration::from_millis(500));
    assert_eq!(relay.connections(), 0, "the status went online");
    fs::remove_dir_all(&base).unwrap();
}
