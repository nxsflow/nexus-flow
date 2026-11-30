//! NEX-144: the keys of the coordination space (RFC 0005, "Goal ids"; RFC 0009, "Request ids").
//! A member mints the next key with its tag there as the highest goal or request number of that
//! tag plus one, so goals and requests share one numbering per tag. A key resolves in either
//! collection, and two objects with one key fail with `ambiguous_key`, of one collection or of
//! two (NXS-159). A member that holds a freed tag mints only after a sync, or once it created a
//! goal or opened a request with that tag itself (NXS-254).

mod common;

use std::fs;
use std::path::PathBuf;

use common::{block_on, data_dir, keys, scratch};
use nexus_flow_store::coordination_keys::{self, Keyed, GOALS, REQUESTS};
use nexus_flow_store::data_dir::DataDir;
use nexus_flow_store::id::SpaceId;
use nexus_flow_store::members;
use nexus_flow_store::opened::{self, Opened};
use nexus_flow_store::requests;
use nexus_flow_store::space::init;
use nexus_flow_store::tickets::keys::{self, KeyError};
use nocentraldb::{ObjectId, Value};

/// A repository whose device created a coordination space, and that space's id.
struct Group {
    base: PathBuf,
    data: DataDir,
    space: SpaceId,
}

impl Group {
    fn new(test: &str) -> Group {
        let base = scratch(test);
        let data = data_dir(&base.join("data"));
        block_on(init(&base.join("repo"), &data, keys(&data))).unwrap();
        let mut opened =
            block_on(opened::repository(&base.join("repo"), &data, keys(&data))).unwrap();
        let space = block_on(requests::create(&mut opened, Some("app")))
            .unwrap()
            .coordination;
        Group { base, data, space }
    }

    fn open(&self) -> Opened {
        block_on(opened::repository(
            &self.base.join("repo"),
            &self.data,
            keys(&self.data),
        ))
        .unwrap()
    }

    /// The device's tag: the same in every space it is a member of.
    fn tag(&self) -> String {
        block_on(members::list(&self.open()))
            .unwrap()
            .into_iter()
            .next()
            .and_then(|m| m.tag)
            .expect("the device has a tag")
    }

    /// Writes a goal with `key` into the coordination space, and returns its object id.
    fn goal(&self, key: &str) -> ObjectId {
        let written = block_on(self.open().write(&self.space, |w| {
            w.create(
                GOALS,
                [
                    ("key", Value::from(key)),
                    ("title", Value::from("A goal")),
                    ("status", Value::from("later")),
                ],
            )
            .map(drop)
        }))
        .unwrap();
        written.ids[0]
    }

    /// Writes a request with `key` and `status` into the coordination space, addressed to the
    /// group's one repository, and returns its object id.
    fn request(&self, key: &str, status: &str) -> ObjectId {
        let opened = self.open();
        let records =
            block_on(opened.find(&self.space, "requestsRepository", "byName", Vec::new())).unwrap();
        let to = records[0].id();
        let written = block_on(opened.write(&self.space, |w| {
            w.create(
                REQUESTS,
                [
                    ("key", Value::from(key)),
                    ("title", Value::from("A request")),
                    ("from", Value::from(to)),
                    ("to", Value::from(to)),
                    ("status", Value::from(status)),
                ],
            )
            .map(drop)
        }))
        .unwrap();
        written.ids[0]
    }
}

impl Drop for Group {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

#[test]
fn a_member_with_no_goals_or_requests_starts_at_1() {
    let group = Group::new("coordination-keys-first");

    let key = block_on(coordination_keys::mint(&group.open(), &group.space)).unwrap();

    assert_eq!(key.to_string(), format!("{}.1", group.tag()));
}

#[test]
fn the_next_key_is_the_highest_goal_number_of_the_tag_plus_one() {
    let group = Group::new("coordination-keys-next");
    let tag = group.tag();
    let other = if tag == "qa" { "qb" } else { "qa" };
    group.goal(&format!("{tag}.3"));
    group.goal(&format!("{tag}.7"));
    group.goal(&format!("{other}.40"));

    let key = block_on(coordination_keys::mint(&group.open(), &group.space)).unwrap();

    assert_eq!(key.to_string(), format!("{tag}.8"));
}

#[test]
fn goals_of_every_status_count() {
    let group = Group::new("coordination-keys-statuses");
    let tag = group.tag();
    let opened = group.open();
    for (number, status) in ["proposed", "focus", "later", "reached", "dropped"]
        .into_iter()
        .enumerate()
    {
        block_on(opened.write(&group.space, |w| {
            w.create(
                GOALS,
                [
                    ("key", Value::from(format!("{tag}.{}", 10 - number))),
                    ("title", Value::from("A goal")),
                    ("status", Value::from(status)),
                ],
            )
            .map(drop)
        }))
        .unwrap();
    }

    let key = block_on(coordination_keys::mint(&opened, &group.space)).unwrap();

    assert_eq!(key.to_string(), format!("{tag}.11"));
}

#[test]
fn a_key_resolves_to_its_goal() {
    let group = Group::new("coordination-keys-resolve");
    let id = group.goal("qa.1");
    group.goal("qa.2");

    let resolved = block_on(coordination_keys::resolve(
        &group.open(),
        &group.space,
        "qa.1",
    ));

    assert_eq!(
        resolved,
        Ok(Keyed {
            collection: GOALS,
            id
        })
    );
}

#[test]
fn an_object_id_resolves_to_its_goal() {
    let group = Group::new("coordination-keys-resolve-id");
    let id = group.goal("qa.1");

    let resolved = block_on(coordination_keys::resolve(
        &group.open(),
        &group.space,
        &id.to_string(),
    ));

    assert_eq!(
        resolved,
        Ok(Keyed {
            collection: GOALS,
            id
        })
    );
}

#[test]
fn an_unknown_key_fails_with_key_not_found() {
    let group = Group::new("coordination-keys-unknown");
    group.goal("qa.1");

    let refused = block_on(coordination_keys::resolve(
        &group.open(),
        &group.space,
        "qa.2",
    ));

    assert_eq!(
        refused,
        Err(KeyError::KeyNotFound {
            key: "qa.2".to_owned()
        })
    );
}

#[test]
fn two_goals_with_one_key_fail_with_ambiguous_key_and_resolve_by_suffix() {
    let group = Group::new("coordination-keys-ambiguous");
    let first = group.goal("qa.3");
    let second = group.goal("qa.3");
    let opened = group.open();

    let refused = block_on(coordination_keys::resolve(&opened, &group.space, "qa.3"));

    let mut ids = [first, second];
    ids.sort_by_key(ObjectId::to_string);
    let both = keys::shown(&[("qa.3".to_owned(), ids[0]), ("qa.3".to_owned(), ids[1])]);
    assert_eq!(
        refused,
        Err(KeyError::AmbiguousKey {
            key: "qa.3".to_owned(),
            tickets: both.clone()
        })
    );
    for (shown, id) in both.iter().zip(ids) {
        assert_eq!(
            block_on(coordination_keys::resolve(&opened, &group.space, shown)),
            Ok(Keyed {
                collection: GOALS,
                id
            })
        );
    }
}

#[test]
fn the_refusals_name_no_ticket_in_the_coordination_space() {
    let group = Group::new("coordination-keys-messages");
    group.goal("qa.3");
    group.goal("qa.3");
    let opened = group.open();

    let unknown = block_on(coordination_keys::resolve(&opened, &group.space, "qa.2")).unwrap_err();
    let shared = block_on(coordination_keys::resolve(&opened, &group.space, "qa.3")).unwrap_err();

    assert_eq!(
        unknown.to_string(),
        "nothing in this space has the key qa.2"
    );
    assert!(
        shared
            .to_string()
            .starts_with("qa.3 names 2 objects of this space: qa.3~"),
        "{shared}"
    );
}

#[test]
fn the_next_key_counts_the_request_numbers_of_every_status_too() {
    let group = Group::new("coordination-keys-requests");
    let tag = group.tag();
    group.goal(&format!("{tag}.3"));
    for (number, status) in ["open", "accepted", "declined", "done"]
        .into_iter()
        .enumerate()
    {
        group.request(&format!("{tag}.{}", 9 - number), status);
    }

    let key = block_on(coordination_keys::mint(&group.open(), &group.space)).unwrap();

    assert_eq!(key.to_string(), format!("{tag}.10"));
}

#[test]
fn a_key_resolves_to_its_request() {
    let group = Group::new("coordination-keys-resolve-request");
    group.goal("qa.1");
    let id = group.request("qa.2", "open");

    let resolved = block_on(coordination_keys::resolve(
        &group.open(),
        &group.space,
        "qa.2",
    ));

    assert_eq!(
        resolved,
        Ok(Keyed {
            collection: REQUESTS,
            id
        })
    );
}

#[test]
fn a_goal_and_a_request_with_one_key_fail_with_ambiguous_key() {
    let group = Group::new("coordination-keys-ambiguous-request");
    let goal = group.goal("qa.3");
    let request = group.request("qa.3", "open");
    let opened = group.open();

    let refused = block_on(coordination_keys::resolve(&opened, &group.space, "qa.3"));

    let mut ids = [goal, request];
    ids.sort_by_key(ObjectId::to_string);
    let both = keys::shown(&[("qa.3".to_owned(), ids[0]), ("qa.3".to_owned(), ids[1])]);
    assert_eq!(
        refused,
        Err(KeyError::AmbiguousKey {
            key: "qa.3".to_owned(),
            tickets: both
        })
    );
}

/// A member id no member of the space has: a removed member's.
const GONE: &str = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";

impl Group {
    /// A removed member's record with the tag `zz` in the coordination space, and the device
    /// retagged to `zz`: the device holds a freed tag there.
    fn take_over_zz(&self) {
        let opened = self.open();
        block_on(opened.write(&self.space, |w| {
            w.create(
                "spaceMember",
                [
                    ("member", Value::from(GONE)),
                    ("role", Value::from("pm")),
                    ("tag", Value::from("zz")),
                ],
            )
            .map(drop)
        }))
        .unwrap();
        block_on(members::retag(&opened, &self.me(), "zz")).unwrap();
    }

    /// The member the device runs as.
    fn me(&self) -> String {
        block_on(members::list(&self.open()))
            .unwrap()
            .into_iter()
            .next()
            .expect("the device is listed")
            .member
    }

    /// Sets the creator field `field` of the object `id` of `collection` to `member`.
    fn created_by(&self, collection: &str, id: ObjectId, field: &str, member: &str) {
        block_on(self.open().write(&self.space, |w| {
            w.update(collection, id, [(field, Value::from(member))])
        }))
        .unwrap();
    }
}

#[test]
fn a_member_with_a_freed_tag_waits_for_a_sync_before_minting_a_coordination_key() {
    let group = Group::new("coordination-keys-freed");
    group.take_over_zz();
    let id = group.goal("zz.3");
    group.created_by(GOALS, id, "createdBy", GONE);

    let refused = block_on(coordination_keys::mint(&group.open(), &group.space));

    assert_eq!(
        refused,
        Err(KeyError::NotSynced {
            space: group.space,
            tag: "zz".to_owned()
        })
    );
}

#[test]
fn a_goal_the_member_created_with_its_freed_tag_lets_it_mint_offline() {
    let group = Group::new("coordination-keys-freed-own-goal");
    group.take_over_zz();
    let id = group.goal("zz.4");
    group.created_by(GOALS, id, "createdBy", &group.me());

    let key = block_on(coordination_keys::mint(&group.open(), &group.space)).unwrap();

    assert_eq!(key.to_string(), "zz.5");
}

#[test]
fn a_request_the_member_opened_with_its_freed_tag_lets_it_mint_offline() {
    let group = Group::new("coordination-keys-freed-own-request");
    group.take_over_zz();
    let id = group.request("zz.6", "open");
    group.created_by(REQUESTS, id, "openedBy", &group.me());

    let key = block_on(coordination_keys::mint(&group.open(), &group.space)).unwrap();

    assert_eq!(key.to_string(), "zz.7");
}
