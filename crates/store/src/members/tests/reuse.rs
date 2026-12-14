//! One ad-hoc space per role (RFC 0001, "Roles in a space"; RFC 0011, "One ad-hoc space per
//! role"; decided by the owner, NXS-442): the member that adds a role session creates that role's
//! ad-hoc space only for the repository's first session of the role, and adds every later session
//! of the role to the same space, pm's own included. A space a remove emptied is reused too.
//! Another role gets a space of its own, and so does the same role in another repository.

use nocentraldb::Role;

use super::{block_on, keys, role_files, Repo};
use crate::id::SpaceId;
use crate::members::ad_hoc;
use crate::space::init;

/// Each ad-hoc space the device's database holds, with the ids of its reader members.
fn ad_hoc(repo: &Repo) -> Vec<(SpaceId, Vec<String>)> {
    let opened = repo.opened();
    let mut found = Vec::new();
    for space in block_on(ad_hoc::held(&opened)).unwrap() {
        let readers = block_on(space.members().list())
            .unwrap()
            .into_iter()
            .filter(|m| m.role == Some(Role::Reader))
            .map(|m| m.id.to_string())
            .collect();
        found.push((SpaceId(space.id()), readers));
    }
    found
}

fn a_later_session_of_the_role_joins_the_first_ones_space(role: &str) {
    let repo = Repo::new(&format!("member-reuse-{role}"));
    let first = repo.add(&repo.agent("first"), role, None).unwrap();
    let before = ad_hoc(&repo);
    assert_eq!(before.len(), 1, "the first session's space: {before:?}");

    let later = repo.add(&repo.agent("later"), role, None).unwrap();

    let after = ad_hoc(&repo);
    assert_eq!(after.len(), 1, "no second space: {after:?}");
    assert_eq!(after[0].0, before[0].0, "the same space");
    assert!(after[0].1.contains(&first.member), "{after:?}");
    assert!(after[0].1.contains(&later.member), "{after:?}");
}

#[test]
fn a_later_role_session_joins_its_roles_ad_hoc_space() {
    a_later_session_of_the_role_joins_the_first_ones_space("coder");
}

#[test]
fn a_later_pm_joins_pms_own_ad_hoc_space() {
    a_later_session_of_the_role_joins_the_first_ones_space("pm");
}

#[test]
fn a_session_after_the_removed_one_reuses_the_space_it_emptied() {
    let repo = Repo::new("member-reuse-after-remove");
    let first = repo.add(&repo.agent("first"), "coder", None).unwrap();
    let space = ad_hoc(&repo)[0].0;
    block_on(crate::members::remove(&repo.opened(), &first.member)).unwrap();

    let later = repo.add(&repo.agent("later"), "coder", None).unwrap();

    assert_eq!(ad_hoc(&repo), vec![(space, vec![later.member])]);
}

#[test]
fn another_role_gets_an_ad_hoc_space_of_its_own() {
    let repo = Repo::new("member-reuse-other-role");
    role_files(&repo.repo(), &["legal"]);
    let coder = repo.add(&repo.agent("coder"), "coder", None).unwrap();

    let legal = repo.add(&repo.agent("legal"), "legal", None).unwrap();

    let spaces = ad_hoc(&repo);
    assert_eq!(spaces.len(), 2, "{spaces:?}");
    assert!(spaces.iter().any(|(_, r)| r == &vec![coder.member.clone()]));
    assert!(spaces.iter().any(|(_, r)| r == &vec![legal.member.clone()]));
}

#[test]
fn the_same_role_in_another_repository_gets_an_ad_hoc_space_of_its_own() {
    let repo = Repo::new("member-reuse-other-repository");
    let other = repo.base.join("other");
    std::fs::create_dir_all(&other).unwrap();
    block_on(init(&other, &repo.data, keys(&repo.data))).unwrap();
    role_files(&other, &["coder"]);
    let here = repo.add(&repo.agent("here"), "coder", None).unwrap();
    let opened_other = block_on(crate::opened::repository(
        &other,
        &repo.data,
        keys(&repo.data),
    ))
    .unwrap();

    let there = block_on(crate::members::add(
        &opened_other,
        &repo.agent("there"),
        "coder",
        None,
        None,
        None,
    ))
    .unwrap();

    let spaces = ad_hoc(&repo);
    assert_eq!(spaces.len(), 2, "{spaces:?}");
    assert!(spaces.iter().any(|(_, r)| r == &vec![here.member.clone()]));
    assert!(spaces.iter().any(|(_, r)| r == &vec![there.member.clone()]));
}
