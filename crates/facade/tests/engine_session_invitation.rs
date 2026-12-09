//! `Engine::session_invitation` (RFC 0001, "Starting pm", "Starting a role session", "The library
//! seam"): the seam's counterpart of `nxs session invitation`. It gives the invitation of the
//! session the engine runs as again, in the shape `session_start` and `session_complete_pairing`
//! gave it, for a paired pm and for a role session; a pm still waiting to be paired has no
//! invitation to give yet. pm runs on a machine of its own, so its data directory is not the
//! device's.

mod common;

use std::fs;

use common::{block_on, options, scratch};
use nexus_flow_facade::{Engine, Error, SessionError};
use nexus_flow_store::space::init;

#[test]
fn a_paired_pm_gets_the_invitation_complete_pairing_gave() {
    let base = scratch("engine-session-invitation-pm");
    let repo = base.join("repo");
    let setup = options(&base.join("data"));
    block_on(init(&repo, &setup.data, setup.keys.clone())).unwrap();
    let device = block_on(Engine::open_with(&repo, setup)).unwrap();
    let pm_data = || options(&base.join("pm-data"));
    let started = block_on(Engine::session_start_pairing_with(&repo, pm_data())).unwrap();
    let response = block_on(device.member_pair(&started.pairing_request)).unwrap();
    let pm = block_on(Engine::open_with(&repo, pm_data())).unwrap();
    let pm = block_on(pm.as_session(started.session.clone())).unwrap();
    let completed = block_on(pm.session_complete_pairing(&response)).unwrap();
    drop(pm);

    let pm = block_on(Engine::open_with(&repo, pm_data())).unwrap();
    let pm = block_on(pm.as_session(started.session.clone())).unwrap();
    let again = block_on(pm.session_invitation()).unwrap();

    assert_eq!(again, completed);
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_role_session_gets_the_invitation_start_gave() {
    let base = scratch("engine-session-invitation-role");
    let repo = base.join("repo");
    let setup = options(&base.join("data"));
    block_on(init(&repo, &setup.data, setup.keys.clone())).unwrap();
    let started = block_on(Engine::session_start_with(
        &repo,
        options(&base.join("data")),
    ))
    .unwrap();
    let engine = block_on(Engine::open_with(&repo, setup)).unwrap();
    let session = block_on(engine.as_session(started.session.clone())).unwrap();

    let again = block_on(session.session_invitation()).unwrap();

    assert_eq!(again, started);
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_pm_waiting_to_be_paired_is_refused_and_told_to_complete_the_pairing() {
    let base = scratch("engine-session-invitation-waiting");
    let repo = base.join("repo");
    let setup = options(&base.join("data"));
    block_on(init(&repo, &setup.data, setup.keys.clone())).unwrap();
    let pm_data = || options(&base.join("pm-data"));
    let started = block_on(Engine::session_start_pairing_with(&repo, pm_data())).unwrap();
    let pm = block_on(Engine::open_with(&repo, pm_data())).unwrap();
    let pm = block_on(pm.as_session(started.session.clone())).unwrap();

    let refused = block_on(pm.session_invitation());

    let Err(Error::Pairing(SessionError::Waiting { session })) = &refused else {
        panic!("a pm waiting to be paired printed an invitation: {refused:?}");
    };
    assert_eq!(session, &started.session);
    let message = refused.unwrap_err().to_string();
    assert!(message.contains("complete-pairing"), "{message}");
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn the_devices_member_is_no_session() {
    let base = scratch("engine-session-invitation-device");
    let repo = base.join("repo");
    let setup = options(&base.join("data"));
    block_on(init(&repo, &setup.data, setup.keys.clone())).unwrap();
    let device = block_on(Engine::open_with(&repo, setup)).unwrap();

    let refused = block_on(device.session_invitation());

    assert!(
        matches!(refused, Err(Error::Pairing(SessionError::NotASession))),
        "{refused:?}"
    );
    fs::remove_dir_all(&base).unwrap();
}
