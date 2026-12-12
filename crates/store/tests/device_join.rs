//! A further device of a developer joins their account by NoCentralDB's pairing (RFC 0001,
//! "Joining a further device"; NoCentralDB RFC 0010, "Adding a device or an agent to an
//! account"): the new device opens its database for pairing and hands out its invitation; a
//! device of the account pairs it and answers; the new device completes the pairing with that
//! answer and then belongs to the account. A device whose database already belongs to an account
//! is refused, and nothing changes.

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::{block_on, data_dir, keys, scratch};
use nexus_flow_store::data_dir::DataDir;
use nexus_flow_store::device_join::{self, DeviceJoinError, JoinState};
use nexus_flow_store::members::{self, MemberKind};
use nexus_flow_store::opened::{self, Opened};
use nexus_flow_store::space::init;
use nocentraldb::Invitation;

/// A repository with a space the developer's first device created, and the data directory of
/// their new device, a machine of its own.
struct Setup {
    repo: PathBuf,
    first: DataDir,
    new: DataDir,
}

impl Setup {
    fn new(test: &str) -> (PathBuf, Setup) {
        let base = scratch(test);
        let repo = base.join("repo");
        let first = data_dir(&base.join("data"));
        let new = data_dir(&base.join("new-data"));
        block_on(init(&repo, &first, keys(&first))).unwrap();
        (base, Setup { repo, first, new })
    }

    fn first(&self) -> Opened {
        block_on(opened::repository(
            &self.repo,
            &self.first,
            keys(&self.first),
        ))
        .unwrap()
    }
}

fn cleanup(base: &Path) {
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn a_second_device_is_paired_into_the_account_and_joins_the_first_devices_spaces() {
    let (base, setup) = Setup::new("device-join");

    let requested = block_on(device_join::request(
        &setup.repo,
        &setup.new,
        keys(&setup.new),
    ))
    .unwrap();
    assert_eq!(requested.state, JoinState::Waiting);
    let invitation: Invitation = requested.invitation.parse().unwrap();
    assert_eq!(
        requested.member_id.as_deref(),
        Some(invitation.member().to_string().as_str()),
        "the waiting device knows its member id (R16)"
    );
    assert_eq!(requested.account_fingerprint, None, "it has no account yet");
    assert!(
        requested.invitation.starts_with("ncdb-invite-1:"),
        "{}",
        requested.invitation
    );

    let first = setup.first();
    let account = block_on(members::list(&first)).unwrap()[0].account.clone();
    let paired = block_on(device_join::pair(&first, &requested.invitation)).unwrap();
    assert_eq!(paired.state, JoinState::Paired);
    assert_eq!(
        paired.account_fingerprint.as_deref(),
        Some(account.as_str())
    );
    assert!(
        paired.answer.starts_with("ncdb-pair-1:"),
        "{}",
        paired.answer
    );
    let listed = block_on(members::list(&first)).unwrap();
    let joined = listed
        .iter()
        .find(|m| Some(&m.member) == paired.member_id.as_ref())
        .unwrap_or_else(|| panic!("the new device is a member of the space: {listed:?}"));
    assert_eq!(joined.kind, MemberKind::Device);
    assert_eq!(joined.account, account, "it belongs to the same account");
    drop(first);

    let completed = block_on(device_join::complete(
        &setup.repo,
        &setup.new,
        keys(&setup.new),
        &paired.answer,
    ))
    .unwrap();
    assert_eq!(completed.state, JoinState::Paired);
    assert_eq!(completed.member_id, requested.member_id);
    assert_eq!(
        paired.member_id, requested.member_id,
        "the device of the account names the member the new device names"
    );
    assert_eq!(
        completed.account_fingerprint.as_deref(),
        Some(account.as_str())
    );
    assert!(
        completed.invitation.starts_with("ncdb-invite-1:"),
        "{}",
        completed.invitation
    );
    assert_ne!(
        completed.invitation, requested.invitation,
        "the completed invitation carries the account's certificate"
    );
    cleanup(&base);
}

#[test]
fn a_device_that_belongs_to_an_account_is_refused_and_keeps_its_database() {
    let (base, setup) = Setup::new("device-join-refused");
    let before = block_on(members::list(&setup.first())).unwrap();

    let refused = block_on(device_join::request(
        &setup.repo,
        &setup.first,
        keys(&setup.first),
    ));

    assert!(
        matches!(refused, Err(DeviceJoinError::InAccount { .. })),
        "{refused:?}"
    );
    assert_eq!(block_on(members::list(&setup.first())).unwrap(), before);
    cleanup(&base);
}

#[test]
fn the_paired_device_gets_a_record_with_the_pairing_devices_role_and_its_own_tag() {
    let (base, setup) = Setup::new("device-join-record");
    let requested = block_on(device_join::request(
        &setup.repo,
        &setup.new,
        keys(&setup.new),
    ))
    .unwrap();
    let first = setup.first();

    let paired = block_on(device_join::pair(&first, &requested.invitation)).unwrap();

    let listed = block_on(members::list(&first)).unwrap();
    let owner = listed
        .iter()
        .find(|m| Some(&m.member) != paired.member_id.as_ref())
        .unwrap();
    let joined = listed
        .iter()
        .find(|m| Some(&m.member) == paired.member_id.as_ref())
        .unwrap();
    assert_eq!(owner.role.as_deref(), Some(members::OWNER));
    assert_eq!(joined.role, owner.role, "{listed:?}");
    assert!(joined.tag.is_some(), "{listed:?}");
    assert_ne!(joined.tag, owner.tag, "{listed:?}");
    cleanup(&base);
}

#[test]
fn a_waiting_device_gives_its_invitation_again_and_a_wrong_answer_leaves_it_waiting() {
    let (base, setup) = Setup::new("device-join-wrong");
    let request = || {
        block_on(device_join::request(
            &setup.repo,
            &setup.new,
            keys(&setup.new),
        ))
    };
    let first = request().unwrap();

    assert_eq!(request().unwrap(), first, "it still waits");
    let wrong = block_on(device_join::complete(
        &setup.repo,
        &setup.new,
        keys(&setup.new),
        "ncdb-pair-1:AAAA",
    ));
    assert!(
        matches!(wrong, Err(DeviceJoinError::Pairing { .. })),
        "{wrong:?}"
    );
    assert_eq!(request().unwrap(), first, "it still waits");
    cleanup(&base);
}

#[test]
fn an_answer_on_a_device_that_never_asked_is_refused_and_creates_nothing() {
    let (base, setup) = Setup::new("device-join-unasked");

    let refused = block_on(device_join::complete(
        &setup.repo,
        &setup.new,
        keys(&setup.new),
        "ncdb-pair-1:AAAA",
    ));

    assert!(
        matches!(refused, Err(DeviceJoinError::NotRequested)),
        "{refused:?}"
    );
    assert!(!setup.new.device().exists());
    cleanup(&base);
}
