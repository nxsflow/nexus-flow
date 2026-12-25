//! The members of a factory space (RFC 0013, "Members and roles in the factory space"): the device
//! that adds pm adds it as a reader of the repository's and the coordination's factory spaces in
//! the same step, with its `spaceMember` record there; other developers' devices and manufakt.io
//! are readers; the frame role `ci` is a reader of the repository's factory space only, and of no
//! other space; a role session and the migration member are no members of a factory space.

use super::{block_on, Repo};
use crate::factory::record;
use crate::members::{self, factory_role, space_role, SpaceRole};
use crate::opened;
use crate::requests;
use crate::space_kind::SpaceKind;

#[test]
fn the_roles_in_a_factory_space_follow_rfc_0013() {
    let table = [
        ("owner", Some(SpaceRole::Admin), Some(SpaceRole::Admin)),
        (
            "developer",
            Some(SpaceRole::Reader),
            Some(SpaceRole::Reader),
        ),
        ("app", Some(SpaceRole::Reader), Some(SpaceRole::Reader)),
        ("pm", Some(SpaceRole::Reader), Some(SpaceRole::Reader)),
        ("ci", Some(SpaceRole::Reader), None),
        ("migration", None, None),
        ("coder", None, None),
        ("legal", None, None),
    ];
    for (role, repository, coordination) in table {
        assert_eq!(
            factory_role(role, SpaceKind::Repository),
            repository,
            "{role} in the repository's factory space"
        );
        assert_eq!(
            factory_role(role, SpaceKind::Coordination),
            coordination,
            "{role} in the coordination's factory space"
        );
    }
}

#[test]
fn ci_is_a_member_of_no_repository_or_coordination_space() {
    for kind in SpaceKind::ALL {
        assert_eq!(space_role("ci", kind), None, "{kind:?}");
    }
}

/// The record and the NoCentralDB role of `member` in the factory space of the space `opened`'s
/// first open space names.
fn in_factory(repo: &Repo, of: &opened::Opened, member: &str) -> members::SessionRecord {
    let factory = block_on(record::read(of))
        .unwrap()
        .expect("a factory space");
    let opened = repo.opened();
    block_on(members::record_of(&opened, factory, member))
        .unwrap()
        .unwrap_or_else(|| members::SessionRecord {
            role: None,
            tag: None,
            added: None,
            session_name: None,
            access: None,
        })
}

#[test]
fn pm_is_added_as_a_reader_of_both_factory_spaces() {
    let repo = Repo::new("member-add-factory-pm");
    block_on(requests::create(&mut repo.opened(), Some("alpha"))).unwrap();
    let invitation = repo.agent("pm");

    let pm = repo.add(&invitation, "pm", None).unwrap();

    let opened = repo.opened();
    let own = in_factory(&repo, &opened, &pm.member);
    assert_eq!(own.access.as_deref(), Some("reader"));
    assert_eq!(own.role.as_deref(), Some("pm"));
    assert_eq!(own.tag, None, "nobody mints a key in a factory space");
    let coordination = opened
        .spaces()
        .iter()
        .find(|(id, _)| opened.kind(id) == Some(SpaceKind::Coordination))
        .map(|(id, _)| *id)
        .expect("the checkout names its coordination space");
    let data = &repo.data;
    let in_coordination =
        block_on(opened::space(coordination, None, data, super::keys(data))).unwrap();
    let group = in_factory(&repo, &in_coordination, &pm.member);
    assert_eq!(group.access.as_deref(), Some("reader"));
    assert_eq!(group.role.as_deref(), Some("pm"));
}

#[test]
fn a_role_session_is_no_member_of_the_factory_space() {
    let repo = Repo::new("member-add-factory-coder");
    let invitation = repo.agent("coder");

    let coder = repo.add(&invitation, "coder", None).unwrap();

    let opened = repo.opened();
    assert_eq!(in_factory(&repo, &opened, &coder.member).access, None);
}

#[test]
fn ci_is_added_as_a_reader_of_the_repositorys_factory_space_alone() {
    let repo = Repo::new("member-add-factory-ci");
    block_on(requests::create(&mut repo.opened(), Some("alpha"))).unwrap();
    let invitation = repo.agent("ci");

    let ci = repo.add(&invitation, "ci", None).unwrap();

    let opened = repo.opened();
    let own = in_factory(&repo, &opened, &ci.member);
    assert_eq!(own.access.as_deref(), Some("reader"));
    assert_eq!(own.role.as_deref(), Some("ci"));
    for (id, _) in opened.spaces() {
        let record = block_on(members::record_of(&opened, *id, &ci.member)).unwrap();
        assert_eq!(
            record.and_then(|r| r.access),
            None,
            "ci is no member of the {:?} space",
            opened.kind(id)
        );
    }
}

#[test]
fn a_session_of_pm_is_accepted_into_the_factory_space_as_a_reader() {
    let repo = Repo::new("member-prepare-factory-pm");
    let opened = repo.opened();
    let factory = block_on(record::read(&opened)).unwrap().unwrap();

    let prepared = block_on(members::session::prepare(&opened, "pm"))
        .unwrap()
        .expect("pm has its role file");

    assert!(
        prepared
            .spaces()
            .contains(&(factory, nocentraldb::Role::Reader)),
        "{prepared:?}"
    );
    let coder = block_on(members::session::prepare(&opened, "coder"))
        .unwrap()
        .unwrap();
    assert!(
        coder.spaces().iter().all(|(id, _)| *id != factory),
        "{coder:?}"
    );
}
