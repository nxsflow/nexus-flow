//! NXS-427: an import writes through a member of its own with the tag the owner chose, and the
//! device holds what it wrote once the import ends, signed by that member, which is then gone.

use nocentraldb::Value;

use super::begin;
use crate::members::tests::{block_on, Repo, DEVICE_TAG};
use crate::members::{self, MemberKind};
use crate::migration::linear::{create, held, NewTicket};
use crate::migration::member::MigrationMemberError;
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
        by: "linear:Ada Example".to_owned(),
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

/// How long the import waits in these tests for a device that never receives.
const WATCH: std::time::Duration = std::time::Duration::from_millis(500);

/// NXS-478: an import whose device does not receive what its member wrote keeps the member and
/// its database, which hold the only copy of the writes, and fails. The next import of the same
/// source discards that member and writes what the device misses, so it ends holding the ticket.
#[test]
fn an_import_whose_device_did_not_receive_keeps_its_member_and_the_rerun_imports() {
    let repo = Repo::new("linear-run-unreceived");
    let run = block_on(begin(
        &repo.repo(),
        &repo.data,
        crate::members::tests::keys(&repo.data),
        "linear-1",
        "linear:NXS",
        "lx",
    ))
    .unwrap();
    let kept = run.member().member.clone();
    block_on(run.device.db().sync().pause());
    block_on(create(run.writer(), &new_ticket("NXS-1", "lx.1"))).unwrap();

    let ended = block_on(run.end_within(&["NXS-1".to_owned()], WATCH));

    assert!(ended.is_err(), "the device did not receive: {ended:?}");
    let folder = repo.data.migration("linear-1").unwrap();
    assert!(
        folder.join("db").is_dir() && folder.join("member.keys").is_file(),
        "the member's database and keys are kept"
    );
    let listed = block_on(members::list(&repo.opened())).unwrap();
    assert!(
        listed.iter().any(|m| m.member == kept),
        "the member stays in the space"
    );

    let rerun = block_on(begin(
        &repo.repo(),
        &repo.data,
        crate::members::tests::keys(&repo.data),
        "linear-2",
        "linear:NXS",
        "lx",
    ))
    .unwrap();
    assert!(!folder.exists(), "the next import discards the kept member");
    let missing = block_on(held(rerun.writer(), &["NXS-1".to_owned()], &[], "lx")).unwrap();
    assert!(missing.tickets.is_empty(), "the device misses the ticket");
    block_on(create(rerun.writer(), &new_ticket("NXS-1", "lx.1"))).unwrap();
    block_on(rerun.end(&["NXS-1".to_owned()])).unwrap();

    let device = repo.opened();
    let held = block_on(held(&device, &["NXS-1".to_owned()], &[], "lx")).unwrap();
    assert_eq!(held.tickets["NXS-1"].key, "lx.1");
    let listed = block_on(members::list(&device)).unwrap();
    assert!(listed.iter().all(|m| m.member != kept));
}

/// NXS-478: removing an import's member deletes its database through NoCentralDB, which never
/// discards: a database that reached the relay and holds a write no relay confirmed is refused
/// and kept with its keys.
#[test]
fn removing_a_member_whose_write_no_relay_confirmed_keeps_its_database() {
    let repo = Repo::new("linear-run-unconfirmed");
    let run = block_on(begin(
        &repo.repo(),
        &repo.data,
        crate::members::tests::keys(&repo.data),
        "linear-1",
        "linear:NXS",
        "lx",
    ))
    .unwrap();
    block_on(run.writer.db().sync().pause());
    block_on(create(run.writer(), &new_ticket("NXS-1", "lx.1"))).unwrap();
    let super::ImportRun {
        writer,
        device,
        member,
        relay,
    } = run;
    drop(writer);

    let removed = block_on(crate::migration::member::remove(&device, &member));

    assert!(
        matches!(removed, Err(MigrationMemberError::NotDeleted { .. })),
        "not refused: {removed:?}"
    );
    let folder = repo.data.migration("linear-1").unwrap();
    assert!(
        folder.join("db").is_dir() && folder.join("member.keys").is_file(),
        "the member's database and keys are kept"
    );
    drop(device);
    drop(relay);
}
