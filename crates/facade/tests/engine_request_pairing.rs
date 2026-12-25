//! `Engine::request_pairing` (RFC 0011, "Joining the person's account without a scan", "Public
//! surfaces this RFC brings"): pm's session, waiting to be paired and syncing through a relay,
//! posts its invitation to the account's pairing mailbox there, and the returned handle gives the
//! same events `nxs session request-pairing` prints: `Waiting` with when the request lapses, then
//! `Challenged` with the two words at the positions a device of the account drew, then `Paired`
//! with pm's certified invitation once that device accepted (NoCentralDB 0.7, NXS-578). A relay that holds no mailbox for the account, a role session
//! and the device's own member are refused before anything waits.
//!
//! The relay is NoCentralDB's in-process test relay.

mod common;

use std::fs;
use std::path::PathBuf;
use std::thread;
use std::time::{Duration, Instant};

use common::{block_on, options, scratch};
use nexus_flow_facade::{
    set_relay, set_session_relay, Engine, Error, MemberKind, Options, PairingEvent, PairingKind,
    PairingRequest, PairingRequested, PairingRequests, PairingWaiting, SessionError,
};
use nexus_flow_store::space::init;
use nexus_flow_store::testing::relay::Relay;

/// How long a sync or a request against the loopback relay may take before the test fails.
const WAIT: Duration = Duration::from_secs(30);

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

/// The device of `pm`'s repository, syncing through a test relay that allows its account, and
/// pm's session syncing through the same relay.
fn account(pm: &Pm) -> Relay {
    fs::create_dir_all(pm.repo.join("factory/roles")).unwrap();
    fs::write(pm.repo.join("factory/roles/pm.md"), "# pm\n").unwrap();
    let relay = block_on(Relay::allowing(&pm.setup.data, pm.setup.keys.clone()));
    set_relay(&pm.setup, &relay.url().parse().unwrap()).unwrap();
    relay
}

/// pm's request to the account `identity`, posted once the device's mailbox reached the relay,
/// and its `waiting` event.
fn posted<'a>(
    engine: &'a Engine,
    identity: &str,
    timeout: Option<Duration>,
) -> (PairingRequested<'a>, PairingWaiting) {
    let until = Instant::now() + WAIT;
    let mut requested = loop {
        match block_on(engine.request_pairing(identity, timeout)) {
            Ok(requested) => break requested,
            Err(Error::Pairing(SessionError::NoMailbox)) if Instant::now() < until => {
                thread::sleep(Duration::from_millis(50));
            }
            Err(e) => panic!("the request is not posted: {e:?}"),
        }
    };
    match block_on(requested.next()) {
        Some(Ok(PairingEvent::Waiting(waiting))) => (requested, waiting),
        other => panic!("not waiting first: {other:?}"),
    }
}

/// The open requests once `count` of them arrived, or once `count` is reached from above.
fn open_once(requests: &PairingRequests<'_>, count: usize) -> Vec<PairingRequest> {
    let until = Instant::now() + WAIT;
    loop {
        let open = requests.open();
        if open.len() == count || Instant::now() >= until {
            return open;
        }
        thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn a_device_of_the_account_accepts_and_pm_is_paired_with_its_certified_invitation() {
    let pm = Pm::new("engine-request-pairing-paired");
    let relay = account(&pm);
    let mut device = block_on(Engine::open_with(&pm.repo, pm.setup.clone())).unwrap();
    let identity = device.account_identity().unwrap();
    let requests = block_on(device.pairing_requests(Some(WAIT))).unwrap();
    let engine = pm.on(&relay);

    let (mut requested, waiting) = posted(&engine, &identity, None);

    assert_eq!(waiting.session, pm.session);
    assert!(waiting.until.ends_with('Z'), "{}", waiting.until);
    let open = open_once(&requests, 1);
    assert_eq!(open.len(), 1, "{open:?}");
    let request = &open[0];
    assert_eq!(request.kind(), PairingKind::Agent);
    let positions = block_on(request.challenge()).unwrap();
    let challenge = match block_on(requested.next()) {
        Some(Ok(PairingEvent::Challenged { session, challenge })) => {
            assert_eq!(session, pm.session);
            challenge
        }
        other => panic!("not challenged: {other:?}"),
    };
    assert_eq!(challenge.positions, positions);
    let [first, second] = &challenge.words;
    let answered = block_on(requests.accept(request, [first, second])).unwrap();

    let paired = match block_on(requested.next()) {
        Some(Ok(PairingEvent::Paired(paired))) => paired,
        other => panic!("not paired: {other:?}"),
    };
    assert!(
        block_on(requested.next()).is_none(),
        "paired is the last event"
    );
    assert_eq!(paired.session, pm.session);
    assert!(paired.invitation.starts_with("ncdb-invite-"));
    // With pm's role file in the working tree, the accept added pm to its spaces, as
    // `nxs member add --role pm` would from the invitation (NOC-1004).
    assert_eq!(
        answered.spaces.len(),
        3,
        "the repository space, pm's ad-hoc space and the repository's factory space, where pm \
         reads (RFC 0013): {answered:?}"
    );
    drop(requests);
    let members = block_on(device.members()).unwrap();
    let added = members
        .iter()
        .find(|m| m.member == paired.member)
        .unwrap_or_else(|| panic!("pm knows the id the device added it by: {members:?}"));
    assert_eq!(added.member, request.member(), "the request named it so");
    assert_eq!(added.kind, MemberKind::Agent);
    assert_eq!(added.role.as_deref(), Some("pm"));
    assert!(added.tag.is_some(), "pm holds a ticket tag: {added:?}");
}

#[test]
fn a_declined_request_fails_with_declined_and_pm_still_waits() {
    let pm = Pm::new("engine-request-pairing-declined");
    let relay = account(&pm);
    let mut device = block_on(Engine::open_with(&pm.repo, pm.setup.clone())).unwrap();
    let identity = device.account_identity().unwrap();
    let requests = block_on(device.pairing_requests(Some(WAIT))).unwrap();
    let engine = pm.on(&relay);
    let (mut requested, _) = posted(&engine, &identity, None);
    let open = open_once(&requests, 1);

    block_on(requests.decline(&open[0])).unwrap();

    let declined = block_on(requested.next());
    assert!(
        matches!(declined, Some(Err(SessionError::Declined))),
        "{declined:?}"
    );
    assert!(
        matches!(
            block_on(engine.session_invitation()),
            Err(Error::Pairing(SessionError::Waiting { .. }))
        ),
        "pm still waits to be paired"
    );
}

#[test]
fn a_timeout_that_runs_out_withdraws_the_request_and_fails_with_expired() {
    let pm = Pm::new("engine-request-pairing-expired");
    let relay = account(&pm);
    let mut device = block_on(Engine::open_with(&pm.repo, pm.setup.clone())).unwrap();
    let identity = device.account_identity().unwrap();
    let requests = block_on(device.pairing_requests(Some(WAIT))).unwrap();
    let engine = pm.on(&relay);
    let (mut requested, _) = posted(&engine, &identity, Some(Duration::from_secs(1)));
    assert_eq!(open_once(&requests, 1).len(), 1);

    let expired = block_on(requested.next());

    let message = match expired {
        Some(Err(e @ SessionError::Expired { reason: None })) => e.to_string(),
        other => panic!("{other:?}"),
    };
    assert!(
        message.contains("the timeout ran out and withdrew it"),
        "{message}"
    );
    assert!(
        open_once(&requests, 0).is_empty(),
        "the device no longer shows the withdrawn request"
    );
}
