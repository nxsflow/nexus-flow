//! `Engine::session_start_pairing`, `Engine::member_pair` and `Engine::session_complete_pairing`
//! (RFC 0001, "Starting pm", "The library seam"): the seam's counterparts of `nxs session start
//! --role pm --pairing`, `nxs member pair` and `nxs session complete-pairing`. pm runs on a
//! machine of its own, so its data directory is not the device's.

mod common;

use std::fs;

use common::{block_on, options, scratch};
use nexus_flow_facade::{Engine, Error, MemberError, MemberKind, SessionError};
use nexus_flow_store::space::init;

#[test]
fn pm_pairs_into_the_devices_account_and_is_added_as_pm() {
    let base = scratch("engine-session-pairing");
    let repo = base.join("repo");
    let setup = options(&base.join("data"));
    block_on(init(&repo, &setup.data, setup.keys.clone())).unwrap();
    fs::create_dir_all(repo.join("factory/roles")).unwrap();
    fs::write(repo.join("factory/roles/pm.md"), "# pm\n").unwrap();
    let device = block_on(Engine::open_with(&repo, setup)).unwrap();

    let started = block_on(Engine::session_start_pairing_with(
        &repo,
        options(&base.join("pm-data")),
    ))
    .unwrap();
    let response = block_on(device.member_pair(&started.pairing_request)).unwrap();
    let pm = block_on(Engine::open_with(&repo, options(&base.join("pm-data")))).unwrap();
    let pm = block_on(pm.as_session(started.session.clone())).unwrap();
    let completed = block_on(pm.session_complete_pairing(&response)).unwrap();

    assert_eq!(completed.session, started.session);
    assert_eq!(completed.member, started.member, "pairing keeps the member");
    let added = block_on(device.member_add(&completed.invitation, "pm", None, None, None)).unwrap();
    assert_eq!(
        completed.member.as_deref(),
        Some(added.member.as_str()),
        "pm knows the id the device adds it by (R16)"
    );
    assert_eq!(added.kind, MemberKind::Agent);
    assert_eq!(added.role.as_deref(), Some("pm"));
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_wrong_response_is_refused_and_a_session_never_pairs() {
    let base = scratch("engine-session-pairing-wrong");
    let repo = base.join("repo");
    let setup = options(&base.join("data"));
    block_on(init(&repo, &setup.data, setup.keys.clone())).unwrap();
    let device = block_on(Engine::open_with(&repo, setup)).unwrap();
    let pm_data = || options(&base.join("pm-data"));
    let started = block_on(Engine::session_start_pairing_with(&repo, pm_data())).unwrap();
    let other = block_on(Engine::session_start_pairing_with(&repo, pm_data())).unwrap();
    let theirs = block_on(device.member_pair(&other.pairing_request)).unwrap();
    let pm = block_on(Engine::open_with(&repo, pm_data())).unwrap();
    let pm = block_on(pm.as_session(started.session.clone())).unwrap();

    let wrong = block_on(pm.session_complete_pairing(&theirs));
    let from_pm = block_on(pm.member_pair(&other.pairing_request));

    assert!(
        matches!(wrong, Err(Error::Pairing(SessionError::Pairing { .. }))),
        "{wrong:?}"
    );
    assert!(
        matches!(from_pm, Err(Error::Member(MemberError::NotAllowed { .. }))),
        "a session holds no account key, so it pairs nobody: {from_pm:?}"
    );
    fs::remove_dir_all(&base).unwrap();
}
