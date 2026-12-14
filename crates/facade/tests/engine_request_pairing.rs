//! `Engine::request_pairing` (RFC 0011, "Joining the person's account without a scan", "Public
//! surfaces this RFC brings"): pm's session, waiting to be paired and syncing through a relay,
//! posts its invitation to the account's pairing mailbox there, and the returned handle gives the
//! same events `nxs session request-pairing` prints: `Waiting` with pm's fingerprint as digits
//! and words and when the request lapses, then `Paired` with pm's certified invitation once a
//! device of the account accepted. A relay that holds no mailbox for the account, a role session
//! and the device's own member are refused before anything waits.
//!
//! The relay is NoCentralDB's in-process test relay.

mod common;

use std::fs;
use std::path::PathBuf;

use common::{block_on, options, scratch};
use nexus_flow_facade::{set_session_relay, Engine, Error, Options, SessionError};
use nexus_flow_store::space::init;
use nexus_flow_store::testing::relay::Relay;

/// An account identity no relay holds a mailbox for.
const NOBODY: &str = "abababababababababababababababababababababababababababababababab";

/// A repository of a device, and pm's session started for pairing with a data directory of its
/// own.
struct Pm {
    base: PathBuf,
    repo: PathBuf,
    setup: Options,
    pm: Options,
    session: nexus_flow_facade::SessionId,
}

impl Pm {
    fn new(test: &str) -> Pm {
        let base = scratch(test);
        let repo = base.join("repo");
        let setup = options(&base.join("data"));
        block_on(init(&repo, &setup.data, setup.keys.clone())).unwrap();
        let pm = options(&base.join("pm-data"));
        let started = block_on(Engine::session_start_pairing_with(&repo, pm.clone())).unwrap();
        Pm {
            base,
            repo,
            setup,
            pm,
            session: started.session,
        }
    }

    /// pm's session, syncing through `relay`.
    fn on(&self, relay: &Relay) -> Engine {
        set_session_relay(&self.pm, &self.session, &relay.url().parse().unwrap()).unwrap();
        let engine = block_on(Engine::open_with(&self.repo, self.pm.clone())).unwrap();
        block_on(engine.as_session(self.session.clone())).unwrap()
    }
}

impl Drop for Pm {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

#[test]
fn a_relay_without_the_accounts_mailbox_refuses_the_request_with_no_mailbox() {
    let pm = Pm::new("engine-request-pairing-no-mailbox");
    let relay = Relay::admitting();
    let engine = pm.on(&relay);

    let refused = block_on(engine.request_pairing(NOBODY, None)).unwrap_err();

    assert!(
        matches!(refused, Error::Pairing(SessionError::NoMailbox)),
        "{refused:?}"
    );
    assert!(
        refused.to_string().contains("nxs member requests"),
        "it says how the mailbox reaches the relay: {refused}"
    );
}

#[test]
fn a_role_session_is_refused_since_pm_adds_it() {
    let pm = Pm::new("engine-request-pairing-role");
    let started = block_on(Engine::session_start_with(&pm.repo, pm.pm.clone())).unwrap();
    let relay = Relay::admitting();
    set_session_relay(&pm.pm, &started.session, &relay.url().parse().unwrap()).unwrap();
    let engine = block_on(Engine::open_with(&pm.repo, pm.pm.clone())).unwrap();
    let engine = block_on(engine.as_session(started.session.clone())).unwrap();

    let refused = block_on(engine.request_pairing(NOBODY, None)).unwrap_err();

    assert!(
        matches!(refused, Error::Pairing(SessionError::RoleSession { .. })),
        "{refused:?}"
    );
}

#[test]
fn the_devices_member_is_no_session_to_pair() {
    let pm = Pm::new("engine-request-pairing-device");
    let device = block_on(Engine::open_with(&pm.repo, pm.setup.clone())).unwrap();

    let refused = block_on(device.request_pairing(NOBODY, None)).unwrap_err();

    assert!(
        matches!(refused, Error::Pairing(SessionError::NotASession)),
        "{refused:?}"
    );
}
