//! Removing a member (RFC 0001, "Ending a session's member"): an admin removes it from every open
//! space it is a member of. Its `spaceMember` record stays, so that who wrote what stays readable
//! (RFC 0001, "Who decided"), and a member added again gets its record back with the new role.
//! A remove that empties the session's ad-hoc space keeps it, its marker and records included,
//! for the next session of that role (RFC 0011, "One ad-hoc space per role"; NXS-442).

use std::fs;
use std::path::PathBuf;

use nocentraldb::{AddMember, Invitation, Role};

use super::{block_on, data_dir, keys, role_files, scratch};
use crate::data_dir::DataDir;
use crate::id::SpaceId;
use crate::members::{self, ad_hoc, Member, MemberError};
use crate::opened::{self, Opened};
use crate::space::init;
use crate::testing;

struct Repo {
    base: PathBuf,
    data: DataDir,
    space: String,
}

impl Repo {
    fn new(test: &str) -> Repo {
        let base = scratch(test);
        let data = data_dir(&base.join("data"));
        let space = block_on(init(&base.join("repo"), &data, keys(&data)))
            .unwrap()
            .space;
        role_files(&base.join("repo"), &["pm", "coder"]);
        Repo { base, data, space }
    }

    fn open(&self) -> Opened {
        block_on(opened::repository(
            &self.base.join("repo"),
            &self.data,
            keys(&self.data),
        ))
        .unwrap()
    }

    fn agent(&self, name: &str) -> String {
        block_on(testing::paired_agent(
            &self.data,
            keys(&self.data),
            &self.base.join(name),
        ))
    }

    fn list(&self) -> Vec<Member> {
        block_on(members::list(&self.open())).unwrap()
    }

    fn add(&self, invitation: &str, role: &str) -> Member {
        block_on(members::add(
            &self.open(),
            invitation,
            role,
            None,
            None,
            None,
        ))
        .unwrap()
    }

    fn remove(&self, member: &str) -> Result<Member, MemberError> {
        block_on(members::remove(&self.open(), member))
    }

    /// The ids of the ad-hoc spaces the device's database holds.
    fn ad_hoc(&self) -> Vec<SpaceId> {
        let opened = self.open();
        block_on(ad_hoc::held(&opened))
            .unwrap()
            .iter()
            .map(|space| SpaceId(space.id()))
            .collect()
    }

    /// How many objects of `collection` the ad-hoc space `id` holds, found through `index`, whose
    /// equality prefix is empty; deleted ones are left out.
    fn objects(&self, id: &SpaceId, collection: &str, index: &str) -> usize {
        let opened = self.open();
        let space = block_on(opened.copy(id)).unwrap().expect("a held space");
        block_on(opened.find_in(&space, collection, index, Vec::new()))
            .unwrap()
            .len()
    }

    /// Adds the member `invitation` names to the ad-hoc space `id` as a reader, beside the
    /// session nexus-flow added there.
    fn add_beside(&self, id: &SpaceId, invitation: &str) {
        let opened = self.open();
        let space = block_on(opened.copy(id)).unwrap().expect("a held space");
        let invitation: Invitation = invitation.parse().unwrap();
        let options = AddMember {
            role: Role::Reader,
            fingerprint: None,
        };
        block_on(space.members().add(&invitation, options)).unwrap();
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

#[test]
fn a_removed_member_is_no_longer_listed() {
    let repo = Repo::new("member-remove");
    let added = repo.add(&repo.agent("coder"), "coder");

    let removed = repo.remove(&added.member).unwrap();

    assert_eq!(removed, added, "remove reports the member as it was");
    let list = repo.list();
    assert_eq!(list.len(), 1, "{list:?}");
    assert!(list.iter().all(|m| m.member != added.member));
}

#[test]
fn a_member_added_again_gets_its_new_role() {
    let repo = Repo::new("member-remove-readd");
    let invitation = repo.agent("agent");
    let first = repo.add(&invitation, "coder");
    repo.remove(&first.member).unwrap();

    let again = repo.add(&invitation, "pm");

    assert_eq!(again.member, first.member);
    let list = repo.list();
    let listed = list.iter().find(|m| m.member == first.member).unwrap();
    assert_eq!(listed.role.as_deref(), Some("pm"));
}

#[test]
fn a_member_that_is_not_one_is_not_found() {
    let repo = Repo::new("member-remove-unknown");
    let unknown = "00".repeat(32);

    let err = repo.remove(&unknown).unwrap_err();

    assert!(matches!(err, MemberError::NotFound { .. }), "{err:?}");
}

#[test]
fn a_text_that_is_no_member_id_is_refused() {
    let repo = Repo::new("member-remove-not-an-id");

    let err = repo.remove("coder on NEX-42").unwrap_err();

    assert!(matches!(err, MemberError::NotAMemberId { .. }), "{err:?}");
}

#[test]
fn the_device_cannot_remove_itself() {
    let repo = Repo::new("member-remove-self");
    let me = repo.list()[0].member.clone();

    let err = repo.remove(&me).unwrap_err();

    assert!(matches!(err, MemberError::Invalid { .. }), "{err:?}");
    assert_eq!(repo.list().len(), 1);
}

#[test]
fn a_member_that_is_not_an_admin_is_refused_and_nothing_changes() {
    let repo = Repo::new("member-remove-not-admin");
    let added = repo.add(&repo.agent("coder"), "coder");
    let admin = repo.agent("second-admin");
    block_on(testing::demote_device(
        &repo.data,
        keys(&repo.data),
        repo.space.parse().unwrap(),
        &admin,
    ));
    let before = repo.list();

    let err = repo.remove(&added.member).unwrap_err();

    assert!(matches!(err, MemberError::NotAdmin { .. }), "{err:?}");
    assert_eq!(repo.list(), before);
}

#[test]
fn a_remove_that_empties_the_ad_hoc_space_keeps_it_with_its_marker_and_records() {
    let repo = Repo::new("member-remove-ad-hoc");
    let added = repo.add(&repo.agent("coder"), "coder");
    let spaces = repo.ad_hoc();
    assert_eq!(spaces.len(), 1, "the add gave no ad-hoc space");
    let space = spaces[0];

    let removed = repo.remove(&added.member).unwrap();

    assert_eq!(removed, added, "remove reports the member as it was");
    assert_eq!(repo.ad_hoc(), vec![space], "the ad-hoc space is gone");
    assert_eq!(repo.objects(&space, "spaceKind", "byKind"), 1, "the marker");
    assert_eq!(
        repo.objects(&space, "spaceMember", "byTag"),
        1,
        "the record"
    );
}

#[test]
fn a_remove_that_leaves_another_member_keeps_the_ad_hoc_space() {
    let repo = Repo::new("member-remove-ad-hoc-kept");
    let added = repo.add(&repo.agent("coder"), "coder");
    let space = repo.ad_hoc()[0];
    repo.add_beside(&space, &repo.agent("beside"));

    repo.remove(&added.member).unwrap();

    assert_eq!(repo.ad_hoc(), vec![space], "the ad-hoc space was deleted");
    assert_eq!(repo.objects(&space, "spaceKind", "byKind"), 1, "the marker");
    assert_eq!(
        repo.objects(&space, "spaceMember", "byTag"),
        1,
        "the record"
    );
}
