//! `nxs member add` on a member already in the repository space, with the role its record there
//! gives it (NXS-652): pm paired and added before the repository joined a coordination space is
//! added to the spaces it is missing, the coordination space and its factory space, with its tag
//! and without a second record anywhere. Another role is still refused.

use super::add::find;
use super::{block_on, keys, Repo};
use crate::factory::record as factory_record;
use crate::id::SpaceId;
use crate::members::{self, record, MemberError};
use crate::opened::{self, Opened};
use crate::requests;
use crate::space_kind::SpaceKind;

/// The coordination space `opened`'s checkout names.
fn coordination(opened: &Opened) -> SpaceId {
    opened
        .spaces()
        .iter()
        .find(|(id, _)| opened.kind(id) == Some(SpaceKind::Coordination))
        .map(|(id, _)| *id)
        .expect("the checkout names its coordination space")
}

/// How many records of `member` the held space `space` holds.
fn records(opened: &Opened, space: SpaceId, member: &str) -> usize {
    let held = block_on(opened.copy(&space))
        .unwrap()
        .expect("a held space");
    block_on(record::tags(opened.db(), &held))
        .unwrap()
        .iter()
        .filter(|(m, _)| m == member)
        .count()
}

#[test]
fn pm_added_before_the_coordination_space_is_added_there_by_a_second_add() {
    let repo = Repo::new("member-readd-pm");
    let invitation = repo.agent("pm");
    let pm = repo.add_tagged(&invitation, "pm", "pq").unwrap();
    block_on(requests::create(&mut repo.opened(), Some("alpha"))).unwrap();

    let again = repo.add(&invitation, "pm", None).unwrap();

    assert_eq!(again.member, pm.member);
    assert_eq!(again.tag.as_deref(), Some("pq"));
    let opened = repo.opened();
    let group = coordination(&opened);
    let there = block_on(members::record_of(&opened, group, &pm.member))
        .unwrap()
        .expect("pm's record in the coordination space");
    assert_eq!(there.access.as_deref(), Some("writer"));
    assert_eq!(there.role.as_deref(), Some("pm"));
    assert_eq!(there.tag.as_deref(), Some("pq"));
    let data = &repo.data;
    let in_group = block_on(opened::space(group, None, data, keys(data))).unwrap();
    let factory = block_on(factory_record::read(&in_group)).unwrap().unwrap();
    let read = block_on(members::record_of(&opened, factory, &pm.member))
        .unwrap()
        .expect("pm's record in the coordination's factory space");
    assert_eq!(read.access.as_deref(), Some("reader"));
    for (id, _) in opened.spaces() {
        assert_eq!(
            records(&opened, *id, &pm.member),
            1,
            "{:?}",
            opened.kind(id)
        );
    }
    assert_eq!(records(&opened, factory, &pm.member), 1);
    assert_eq!(find(&repo.list(), &pm.member).tag.as_deref(), Some("pq"));
}

#[test]
fn a_second_add_with_nothing_missing_writes_no_second_record() {
    let repo = Repo::new("member-readd-nothing-missing");
    let invitation = repo.agent("pm");
    let pm = repo.add(&invitation, "pm", None).unwrap();
    let before = repo.list();

    let again = repo.add(&invitation, "pm", None).unwrap();

    assert_eq!(again.member, pm.member);
    assert_eq!(repo.list(), before);
    let opened = repo.opened();
    let repository = opened.spaces()[0].0;
    assert_eq!(records(&opened, repository, &pm.member), 1);
}

#[test]
fn a_second_add_with_another_role_is_still_refused() {
    let repo = Repo::new("member-readd-other-role");
    let invitation = repo.agent("pm");
    repo.add(&invitation, "pm", None).unwrap();
    block_on(requests::create(&mut repo.opened(), Some("alpha"))).unwrap();
    let before = repo.list();

    let err = repo.add(&invitation, "developer", None).unwrap_err();

    assert!(matches!(err, MemberError::AlreadyMember { .. }), "{err:?}");
    assert_eq!(repo.list(), before);
}
