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

/// The v1 workspace the migration members of these tests are for.
const WORKSPACE: &str = "stream-1";

#[test]
fn the_migration_member_is_an_agent_of_the_account_added_with_role_migration_and_a_tag() {
    let repo = Repo::new("migration-member-create");

    let created = block_on(create(&repo.opened(), "run-1", WORKSPACE)).unwrap();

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
    let created = block_on(create(&repo.opened(), "run-1", WORKSPACE)).unwrap();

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

    let err = block_on(create(&repo.opened(), "run-1", WORKSPACE)).unwrap_err();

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
/// its tag is free, and its folder is gone. A member a run names stays.
#[test]
fn an_orphaned_migration_member_is_discarded_and_a_named_one_stays() {
    let repo = Repo::new("migration-member-orphan");
    let named = block_on(create(&repo.opened(), "run-named", WORKSPACE)).unwrap();
    let orphan = block_on(create(&repo.opened(), "run-orphan", WORKSPACE)).unwrap();
    let names: BTreeSet<String> = [named.member.clone()].into_iter().collect();

    let discarded = block_on(discard_orphans(&repo.opened(), WORKSPACE, &names)).unwrap();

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
fn a_migration_members_folder_names_its_workspace() {
    let repo = Repo::new("migration-member-workspace");

    block_on(create(&repo.opened(), "run-1", WORKSPACE)).unwrap();

    let file = repo.data.migration("run-1").unwrap().join("workspace");
    assert_eq!(std::fs::read_to_string(file).unwrap(), WORKSPACE);
}

/// NXS-389: a run discards only the orphans of its own workspace. A folder of another workspace,
/// or one that names no workspace, is left alone: what cannot be attributed is never discarded.
#[test]
fn only_the_orphans_of_the_callers_workspace_are_discarded() {
    let repo = Repo::new("migration-member-orphan-workspace");
    let own = block_on(create(&repo.opened(), "run-own", WORKSPACE)).unwrap();
    let other = block_on(create(&repo.opened(), "run-other", "stream-2")).unwrap();
    let unnamed = block_on(create(&repo.opened(), "run-unnamed", WORKSPACE)).unwrap();
    let unnamed_folder = repo.data.migration("run-unnamed").unwrap();
    let _ = std::fs::remove_file(unnamed_folder.join("workspace"));

    let discarded = block_on(discard_orphans(&repo.opened(), WORKSPACE, &BTreeSet::new())).unwrap();

    assert_eq!(discarded, vec![own.member.clone()]);
    let list = repo.list();
    assert!(
        list.iter().any(|m| m.member == other.member),
        "another workspace's stays"
    );
    assert!(
        list.iter().any(|m| m.member == unnamed.member),
        "an unattributed one stays"
    );
    assert!(repo.data.migration("run-other").unwrap().is_dir());
    assert!(unnamed_folder.is_dir());
}
