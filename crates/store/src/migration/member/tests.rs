//! The migration member of a run (RFC 0008, "The migration member"): the device creates its keys
//! and database under `<data dir>/migration/<run>/`, pairs it into its own account as an agent in
//! the same process, and adds it to the repository space as writer with a `spaceMember` record of
//! role `migration` and a free tag. At the end of the run the device removes it and deletes its
//! folder, and its tag is free again. A device that is not an admin of the repository space is
//! refused before anything is created.

use std::collections::BTreeSet;

use super::{create, discard_orphans, remove, MigrationMemberError};
use crate::members::tests::{block_on, Repo};
use crate::members::{MemberError, MemberKind};
use crate::testing;

#[test]
fn the_migration_member_is_an_agent_of_the_account_added_with_role_migration_and_a_tag() {
    let repo = Repo::new("migration-member-create");

    let created = block_on(create(&repo.opened(), "run-1")).unwrap();

    let folder = repo.data.migration("run-1").unwrap();
    assert!(folder.join("db").is_dir(), "{}", folder.display());
    assert!(folder.join("member.keys").is_file(), "{}", folder.display());
    let list = repo.list();
    let member = list
        .iter()
        .find(|m| m.member == created.member)
        .expect("the migration member is a member of the repository space");
    let device = list.iter().find(|m| m.kind == MemberKind::Device).unwrap();
    assert_eq!(member.kind, MemberKind::Agent);
    assert_eq!(member.role.as_deref(), Some("migration"));
    assert_eq!(member.tag.as_deref(), Some(created.tag.as_str()));
    assert_ne!(member.tag, device.tag, "a free tag");
    assert_eq!(
        member.account, device.account,
        "paired into the device's account"
    );
}

#[test]
fn after_the_run_the_migration_member_is_gone_with_its_folder_and_its_tag_is_free() {
    let repo = Repo::new("migration-member-remove");
    let created = block_on(create(&repo.opened(), "run-1")).unwrap();

    block_on(remove(&repo.opened(), &created)).unwrap();

    assert!(
        repo.list().iter().all(|m| m.member != created.member),
        "no longer a member"
    );
    assert!(!repo.data.migration("run-1").unwrap().exists());
    let next = repo.agent("next");
    let added = repo.add_tagged(&next, "developer", &created.tag).unwrap();
    assert_eq!(
        added.tag.as_deref(),
        Some(created.tag.as_str()),
        "the tag is free"
    );
}

#[test]
fn a_device_that_is_not_an_admin_is_refused_and_nothing_is_created() {
    let repo = Repo::new("migration-member-not-admin");
    let admin = repo.agent("second-admin");
    block_on(testing::demote_device(
        &repo.data,
        crate::members::tests::keys(&repo.data),
        repo.space.parse().unwrap(),
        &admin,
    ));
    let before = repo.list();

    let err = block_on(create(&repo.opened(), "run-1")).unwrap_err();

    assert!(
        matches!(
            err,
            MigrationMemberError::Member(MemberError::NotAdmin { .. })
        ),
        "{err:?}"
    );
    assert!(!repo.data.migration("run-1").unwrap().exists());
    assert_eq!(repo.list(), before);
}

/// NXS-389: a migration member whose folder is on this device and whose run no run of the space
/// names, as a run killed before the device held it leaves, is discarded: it leaves the space,
/// its tag is free, and its folder is gone. A member a run names stays, and so does a folder whose
/// database is open.
#[test]
fn an_orphaned_migration_member_is_discarded_and_a_named_one_stays() {
    let repo = Repo::new("migration-member-orphan");
    let named = block_on(create(&repo.opened(), "run-named")).unwrap();
    let orphan = block_on(create(&repo.opened(), "run-orphan")).unwrap();
    let names: BTreeSet<String> = [named.member.clone()].into_iter().collect();

    let discarded = block_on(discard_orphans(&repo.opened(), &names)).unwrap();

    assert_eq!(discarded, vec![orphan.member.clone()]);
    let list = repo.list();
    assert!(
        list.iter().all(|m| m.member != orphan.member),
        "the orphan left"
    );
    assert!(
        list.iter().any(|m| m.member == named.member),
        "the named one stays"
    );
    assert!(!repo.data.migration("run-orphan").unwrap().exists());
    assert!(repo.data.migration("run-named").unwrap().is_dir());
}

#[test]
fn an_orphaned_migration_member_whose_database_is_open_stays() {
    let repo = Repo::new("migration-member-orphan-open");
    let orphan = block_on(create(&repo.opened(), "run-open")).unwrap();
    let folder = repo.data.migration("run-open").unwrap();
    let held = block_on(nocentraldb::Db::open(
        nocentraldb::OpenOptions::new(crate::model::LOCK)
            .agent()
            .path(folder.join("db"))
            .key_file(folder.join("member.keys")),
    ))
    .unwrap();

    let discarded = block_on(discard_orphans(&repo.opened(), &BTreeSet::new())).unwrap();

    assert!(discarded.is_empty(), "{discarded:?}");
    assert!(repo.list().iter().any(|m| m.member == orphan.member));
    assert!(folder.is_dir());
    drop(held);
}
