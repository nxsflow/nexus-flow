//! NXS-427: an import writes through a member of its own with the tag the owner chose, and the
//! device holds what it wrote once the import ends, signed by that member, which is then gone.

use nocentraldb::Value;

use super::begin;
use crate::members::tests::{block_on, Repo, DEVICE_TAG};
use crate::members::{self, MemberKind};
use crate::migration::linear::{create, held, NewTicket};
use crate::migration::replay::Field;
use crate::tickets::keys::TICKETS;

fn new_ticket(identifier: &str, key: &str) -> NewTicket {
    NewTicket {
        identifier: identifier.to_owned(),
        key: key.to_owned(),
        fields: vec![
            ("type", Field::Text("chore".to_owned())),
            ("title", Field::Text("Imported".to_owned())),
            ("status", Field::Text("open".to_owned())),
        ],
        labels: vec![],
        created_at: "2026-11-01T10:00:00.000Z".to_owned(),
        updated_at: "2026-11-01T10:00:00.000Z".to_owned(),
        by: "linear:Carsten Koch".to_owned(),
        first_note: "Imported from Linear.".to_owned(),
    }
}

#[test]
fn an_import_writes_through_its_own_member_with_the_chosen_tag() {
    let repo = Repo::new("linear-run");

    let run = block_on(begin(
        &repo.repo(),
        &repo.data,
        crate::members::tests::keys(&repo.data),
        "linear-1",
        "linear:NXS",
        "lx",
    ))
    .unwrap();
    assert_eq!(run.member().tag, "lx");
    let listed = block_on(members::list(&repo.opened())).unwrap();
    let member = listed
        .iter()
        .find(|m| m.member == run.member().member)
        .expect("the import member is a member while it runs");
    assert_eq!(member.role.as_deref(), Some("migration"));
    assert_eq!(member.kind, MemberKind::Agent);
    block_on(create(run.writer(), &new_ticket("NXS-1", "lx.1"))).unwrap();
    let imported = run.member().member.clone();
    block_on(run.end(&["NXS-1".to_owned()])).unwrap();

    let device = repo.opened();
    let held = block_on(held(&device, &["NXS-1".to_owned()], &[], "lx")).unwrap();
    assert_eq!(held.tickets["NXS-1"].key, "lx.1");
    assert!(!held.tag_held, "the tag is free once the import ends");
    let listed = block_on(members::list(&device)).unwrap();
    assert!(listed.iter().all(|m| m.member != imported));
    let (space, _) = &device.spaces()[0];
    let found =
        block_on(device.find(space, TICKETS, "byV1Id", vec![Value::from("NXS-1")])).unwrap();
    assert_eq!(found.len(), 1);
}

#[test]
fn an_import_refuses_a_tag_a_member_holds() {
    let repo = Repo::new("linear-run-held");

    let refused = block_on(begin(
        &repo.repo(),
        &repo.data,
        crate::members::tests::keys(&repo.data),
        "linear-1",
        "linear:NXS",
        DEVICE_TAG,
    ));

    assert!(refused.is_err());
    let listed = block_on(members::list(&repo.opened())).unwrap();
    assert_eq!(listed.len(), 1, "no import member is left behind");
}
