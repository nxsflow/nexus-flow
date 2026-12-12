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
    assert!(
        requested.member_id.is_some(),
        "the waiting device knows its id (R16)"
    );
    assert_eq!(completed.member_id, requested.member_id);
    assert_eq!(paired.member_id, requested.member_id);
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
        matches!(
            refused,
            Err(Error::DeviceJoin(DeviceJoinError::InAccount { .. }))
        ),
        "{refused:?}"
    );
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_device_in_an_account_pairs_beside_it_only_when_it_leaves_it() {
    let base = scratch("engine-device-join-beside");
    let repo = base.join("repo");
    let first = options(&base.join("data"));
    block_on(init(&repo, &first.data, first.keys.clone())).unwrap();
    let first = block_on(Engine::open_with(&repo, first)).unwrap();
    let person = first.account_identity().unwrap();
    let own = block_on(Engine::device_account_create_with(options(
        &base.join("new-data"),
    )))
    .unwrap()
    .unwrap();

    let refused = block_on(Engine::device_join_request_with(
        &repo,
        options(&base.join("new-data")),
    ));
    assert!(
        matches!(
            refused,
            Err(Error::DeviceJoin(DeviceJoinError::InAccount { .. }))
        ),
        "{refused:?}"
    );
    let requested = block_on(Engine::device_join_leave_account_with(
        &repo,
        options(&base.join("new-data")),
    ))
    .unwrap();
    assert_eq!(requested.state, JoinState::Waiting);
    let again = block_on(Engine::device_join_leave_account_with(
        &repo,
        options(&base.join("new-data")),
    ))
    .unwrap();
    assert_eq!(again.invitation, requested.invitation);
    let paired = block_on(first.device_pair(&requested.invitation)).unwrap();
    let completed = block_on(Engine::device_join_complete_with(
        &repo,
        options(&base.join("new-data")),
        &paired.answer,
    ))
    .unwrap();

    assert_eq!(completed.state, JoinState::Paired);
    assert_eq!(completed.account_identity.as_deref(), Some(person.as_str()));
    let data = options(&base.join("new-data")).data;
    assert!(
        data.root().join("device").is_dir(),
        "the old database is gone"
    );
    assert_eq!(data.device(), data.root().join("device-2"));
    let now = block_on(Engine::device_account_with(options(&base.join("new-data")))).unwrap();
    assert_eq!(now.as_deref(), Some(person.as_str()));
    assert_ne!(now.as_deref(), Some(own.as_str()));
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn leaving_on_a_device_without_an_account_requests_as_usual() {
    let base = scratch("engine-device-join-leave-none");
    let repo = base.join("repo");
    let first = options(&base.join("data"));
    block_on(init(&repo, &first.data, first.keys.clone())).unwrap();

    let requested = block_on(Engine::device_join_leave_account_with(
        &repo,
        options(&base.join("new-data")),
    ))
    .unwrap();

    assert_eq!(requested.state, JoinState::Waiting);
    let data = options(&base.join("new-data")).data;
    assert!(data.root().join("device").is_dir());
    assert!(!data.root().join("device-2").exists());
    fs::remove_dir_all(&base).unwrap();
}
