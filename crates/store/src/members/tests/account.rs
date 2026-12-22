//! The records of the account's other devices (NXS-552): NoCentralDB adds them to every space a
//! device of the account administers, and that device writes their `spaceMember` records with its
//! own role. Only members of kind device of the same account get one; a second run writes nothing,
//! and each member keeps one record.

use nocentraldb::{AddMember, Invitation, Role, Value};

use super::{block_on, Repo};
use crate::members::{own, MemberKind};
use crate::opened::Opened;
use crate::testing;

/// Adds the member of `invitation` to the repository space as a writer through the SDK alone, so
/// it holds no record, as NoCentralDB's own additions do.
fn add_without_record(opened: &Opened, invitation: &str) {
    let invitation: Invitation = invitation.parse().unwrap();
    let options = AddMember {
        role: Role::Writer,
        fingerprint: Some(invitation.fingerprint()),
    };
    let (_, space) = &opened.spaces()[0];
    block_on(space.as_ref().unwrap().members().add(&invitation, options)).unwrap();
}

/// How many records `member` has in the repository space.
fn records(opened: &Opened, repo: &Repo, member: &str) -> usize {
    block_on(opened.find(
        &repo.space.parse().unwrap(),
        "spaceMember",
        "byMember",
        vec![Value::from(member)],
    ))
    .unwrap()
    .len()
}

#[test]
fn an_agent_of_the_account_without_a_record_gets_no_role() {
    let repo = Repo::new("account-records-agent");
    let invitation = repo.agent("pm");
    let opened = repo.opened();
    add_without_record(&opened, &invitation);
    let space = repo.space.parse().unwrap();

    assert_eq!(block_on(own::write_account(&opened)).unwrap(), 0);
    assert_eq!(block_on(own::write_account_in(&opened, &space)).unwrap(), 0);

    let agent = repo
        .list()
        .into_iter()
        .find(|m| m.kind == MemberKind::Agent)
        .expect("the agent is a member");
    assert_eq!(
        agent.role, None,
        "an agent is given its role when it is added"
    );
}

#[test]
fn a_device_of_another_account_without_a_record_gets_no_role() {
    let repo = Repo::new("account-records-other");
    let invitation = block_on(testing::other_device(&repo.base.join("other")));
    let opened = repo.opened();
    add_without_record(&opened, &invitation);

    assert_eq!(block_on(own::write_account(&opened)).unwrap(), 0);

    let list = repo.list();
    let other = list
        .iter()
        .find(|m| m.kind == MemberKind::Device && m.role.is_none());
    assert!(other.is_some(), "the other account's device keeps no role");
}

#[test]
fn a_device_of_the_account_gets_one_record_and_a_second_run_writes_none() {
    let repo = Repo::new("account-records-device");
    let invitation = block_on(testing::paired_device(
        &repo.data,
        super::keys(&repo.data),
        &repo.base.join("second"),
    ));
    let member = invitation
        .parse::<Invitation>()
        .unwrap()
        .member()
        .to_string();
    let opened = repo.opened();
    assert_eq!(
        records(&opened, &repo, &member),
        0,
        "the SDK wrote no record"
    );

    assert_eq!(block_on(own::write_account(&opened)).unwrap(), 1);
    assert_eq!(block_on(own::write_account(&opened)).unwrap(), 0);
    let space = repo.space.parse().unwrap();
    assert_eq!(block_on(own::write_account_in(&opened, &space)).unwrap(), 0);

    assert_eq!(records(&opened, &repo, &member), 1);
    let second = repo
        .list()
        .into_iter()
        .find(|m| m.member == member)
        .expect("the second device is a member");
    assert_eq!(second.role.as_deref(), Some("owner"));
}
