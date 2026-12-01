//! Minting a key (RFC 0002, "Ticket ids", "The number").

use nocentraldb::Value;

use crate::members::tests::{block_on, Repo};
use crate::members::{self, record};
use crate::tickets::keys::{self, Key, KeyError};

/// The tag of the device's own record in `repo`, which `nxs init` wrote.
fn own_tag(repo: &Repo) -> String {
    let me = repo
        .list()
        .into_iter()
        .next()
        .expect("the device is listed");
    me.tag.expect("nxs init gave the device a tag")
}

#[test]
fn a_member_with_no_keys_starts_at_1() {
    let repo = Repo::new("key-mint-first");
    let opened = repo.opened();
    let (space, _) = &opened.spaces()[0];

    let key = block_on(keys::mint(&opened, space)).unwrap();

    assert_eq!(key.to_string(), format!("{}.1", own_tag(&repo)));
    assert_eq!(key.to_string().parse::<Key>(), Ok(key));
}

/// A member id no member of the space has: a removed member's.
const GONE: &str = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";

/// Writes a ticket with `key`, created by `by`, into the first space of `repo`.
fn write_key(repo: &Repo, key: &str, by: &str) {
    let opened = repo.opened();
    let (id, _) = &opened.spaces()[0];
    block_on(opened.write(id, |w| {
        w.create(
            keys::TICKETS,
            [
                ("key", Value::from(key)),
                ("type", Value::from("feature")),
                ("title", Value::from("A ticket")),
                ("status", Value::from("open")),
                ("createdBy", Value::from(by)),
            ],
        )
        .map(drop)
    }))
    .unwrap();
}

/// The member the device runs as in `repo`.
fn me(repo: &Repo) -> String {
    repo.list().into_iter().next().unwrap().member
}

/// A space in which a removed member held the tag `zz` and created `zz.5`, and the device has
/// taken `zz` over with `nxs member retag`.
fn taken_over(test: &str) -> Repo {
    let repo = Repo::new(test);
    let opened = repo.opened();
    let (id, _) = &opened.spaces()[0];
    block_on(opened.write(id, |w| {
        w.create(
            record::COLLECTION,
            [
                ("member", Value::from(GONE)),
                ("role", Value::from("coder")),
                ("tag", Value::from("zz")),
            ],
        )?;
        w.create(
            keys::TICKETS,
            [
                ("key", Value::from("zz.5")),
                ("type", Value::from("feature")),
                ("title", Value::from("The removed member's ticket")),
                ("status", Value::from("open")),
                ("createdBy", Value::from(GONE)),
            ],
        )
        .map(drop)
    }))
    .unwrap();
    let me = repo.list().into_iter().next().unwrap().member;
    block_on(members::retag(&opened, &me, "zz")).unwrap();
    repo
}

#[test]
fn a_member_waits_for_its_first_sync_before_minting_with_a_freed_tag() {
    let repo = taken_over("key-mint-freed-unsynced");
    let opened = repo.opened();
    let (space, _) = &opened.spaces()[0];

    let refused = block_on(keys::mint(&opened, space));

    assert_eq!(
        refused,
        Err(KeyError::NotSynced {
            space: *space,
            tag: "zz".to_owned()
        })
    );
}

#[test]
fn numbers_continue_after_a_freed_tag_is_taken_over() {
    let repo = taken_over("key-mint-freed-synced");
    let opened = repo.opened();
    let (space, _) = &opened.spaces()[0];

    let key = block_on(keys::mint_synced(&opened, space, true)).unwrap();

    assert_eq!(key.to_string(), "zz.6");
}

#[test]
fn a_member_mints_offline_once_it_has_created_a_key_with_its_freed_tag() {
    let repo = taken_over("key-mint-freed-own-key");
    write_key(&repo, "zz.6", &me(&repo));
    let opened = repo.opened();
    let (space, _) = &opened.spaces()[0];

    let key = block_on(keys::mint(&opened, space)).unwrap();

    assert_eq!(key.to_string(), "zz.7");
}

#[test]
fn a_key_the_earlier_holder_created_does_not_lift_the_wait_for_a_sync() {
    let repo = taken_over("key-mint-freed-their-keys");
    write_key(&repo, "zz.6", GONE);
    let opened = repo.opened();
    let (space, _) = &opened.spaces()[0];

    let refused = block_on(keys::mint(&opened, space));

    assert_eq!(
        refused,
        Err(KeyError::NotSynced {
            space: *space,
            tag: "zz".to_owned()
        })
    );
}

#[test]
fn a_key_the_member_created_with_another_tag_does_not_lift_the_wait_for_a_sync() {
    let repo = taken_over("key-mint-freed-other-tag");
    write_key(&repo, "zy.1", &me(&repo));
    let opened = repo.opened();
    let (space, _) = &opened.spaces()[0];

    let refused = block_on(keys::mint(&opened, space));

    assert_eq!(
        refused,
        Err(KeyError::NotSynced {
            space: *space,
            tag: "zz".to_owned()
        })
    );
}
