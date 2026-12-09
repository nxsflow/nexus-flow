//! `Engine::device_join_request_with`, `Engine::device_pair` and
//! `Engine::device_join_complete_with` (RFC 0001, "Joining a further device", "The library
//! seam"): the seam's counterparts of `nxs device join --request`, `nxs device pair` and `nxs
//! device join --answer`. The new device is a machine of its own, so its data directory is not
//! the first device's.

mod common;

use std::fs;

use common::{block_on, options, scratch};
use nexus_flow_facade::{DeviceJoinError, Engine, Error, JoinState, MemberKind};
use nexus_flow_store::space::init;

#[test]
fn a_second_device_joins_the_account_through_the_seam() {
    let base = scratch("engine-device-join");
    let repo = base.join("repo");
    let setup = options(&base.join("data"));
    block_on(init(&repo, &setup.data, setup.keys.clone())).unwrap();
    let first = block_on(Engine::open_with(&repo, setup)).unwrap();

    let requested = block_on(Engine::device_join_request_with(
        &repo,
        options(&base.join("new-data")),
    ))
    .unwrap();
    assert_eq!(requested.state, JoinState::Waiting);
    let paired = block_on(first.device_pair(&requested.invitation)).unwrap();
    let completed = block_on(Engine::device_join_complete_with(
        &repo,
        options(&base.join("new-data")),
        &paired.answer,
    ))
    .unwrap();

    assert_eq!(completed.state, JoinState::Paired);
    assert_eq!(completed.account_fingerprint, paired.account_fingerprint);
    let members = block_on(first.members()).unwrap();
    let joined = members
        .iter()
        .find(|m| Some(&m.member) == paired.member_id.as_ref())
        .expect("the new device is a member");
    assert_eq!(joined.kind, MemberKind::Device);
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_device_in_an_account_does_not_join_another() {
    let base = scratch("engine-device-join-refused");
    let repo = base.join("repo");
    let setup = options(&base.join("data"));
    block_on(init(&repo, &setup.data, setup.keys.clone())).unwrap();

    let refused = block_on(Engine::device_join_request_with(
        &repo,
        options(&base.join("data")),
    ));

    assert!(
        matches!(refused, Err(Error::DeviceJoin(DeviceJoinError::InAccount))),
        "{refused:?}"
    );
    fs::remove_dir_all(&base).unwrap();
}
