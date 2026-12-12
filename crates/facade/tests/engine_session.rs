//! `Engine::session_start` and `Engine::session_end` (RFC 0001, "Starting a role session",
//! "Ending a session's member", "The library seam"): the seam's counterparts of `nxs session
//! start` and `end`. A started session runs, so an engine reopens on it with `as_session`; its
//! invitation is a sub-agent's, which only its parent agent, pm, can add. pm adding it and the
//! session then reading the space through a relay is the store's `sync_session_relay.rs` test.

mod common;

use std::fs;

use common::{block_on, options, scratch};
use nexus_flow_facade::{Engine, Error, MemberError, SessionError};
use nexus_flow_store::space::init;

#[test]
fn a_started_session_runs_and_its_invitation_is_a_sub_agents() {
    let base = scratch("engine-session-start");
    let setup = options(&base.join("data"));
    block_on(init(&base.join("repo"), &setup.data, setup.keys.clone())).unwrap();
    fs::create_dir_all(base.join("repo/factory/roles")).unwrap();
    fs::write(base.join("repo/factory/roles/coder.md"), "# coder\n").unwrap();

    let started = block_on(Engine::session_start_with(
        &base.join("repo"),
        options(&base.join("data")),
    ))
    .unwrap();

    assert!(started.invitation.starts_with("ncdb-invite-1:"));
    let member = started.member.as_deref().unwrap_or_default();
    assert!(
        member.len() == 64 && member.bytes().all(|b| b.is_ascii_hexdigit()),
        "the session's member id (R16): {:?}",
        started.member
    );
    let device = block_on(Engine::open_with(&base.join("repo"), setup)).unwrap();
    let refused = block_on(device.member_add(&started.invitation, "coder", None, None, None));
    assert!(
        matches!(refused, Err(Error::Member(MemberError::NotAllowed { .. }))),
        "a device added the session, which only its parent agent may: {refused:?}"
    );
    let session = block_on(device.as_session(started.session));
    assert!(session.is_ok(), "the started session does not run");
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn an_ended_session_no_longer_runs() {
    let base = scratch("engine-session-end");
    let setup = options(&base.join("data"));
    block_on(init(&base.join("repo"), &setup.data, setup.keys.clone())).unwrap();
    let started = block_on(Engine::session_start_with(
        &base.join("repo"),
        options(&base.join("data")),
    ))
    .unwrap();
    let engine = block_on(Engine::open_with(&base.join("repo"), setup)).unwrap();
    let session = block_on(engine.as_session(started.session.clone())).unwrap();

    let ended = block_on(session.session_end(None)).unwrap();

    assert_eq!(ended.session, started.session);
    let device = block_on(Engine::open_with(
        &base.join("repo"),
        options(&base.join("data")),
    ))
    .unwrap();
    let again = block_on(device.as_session(started.session)).unwrap_err();
    assert!(again.to_string().contains("not running"), "{again}");
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn the_device_engine_is_no_session_to_end() {
    let base = scratch("engine-session-device");
    let setup = options(&base.join("data"));
    block_on(init(&base.join("repo"), &setup.data, setup.keys.clone())).unwrap();
    let engine = block_on(Engine::open_with(&base.join("repo"), setup)).unwrap();

    let err = block_on(engine.session_end(None)).unwrap_err();

    assert!(
        matches!(err, Error::SessionEnd(SessionError::NotASession)),
        "{err:?}"
    );
    assert!(base.join("data/device").exists());
    fs::remove_dir_all(&base).unwrap();
}
