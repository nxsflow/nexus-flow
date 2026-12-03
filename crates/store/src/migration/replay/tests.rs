//! The move's write of one replayed v1 op (RFC 0008, "How the ops are replayed", "The migration
//! records"): one change writes the op's difference to the tickets it touched and the op's
//! migration record. A ticket is created with a key minted for the writer, its v1 id in `v1Id`,
//! `createdBy` and `updatedBy` as `v1:<author>`, its times from the op, and the note "Moved from
//! v1 as `<id>`."; an op with no effect writes its record alone, with `noEffect`.

use nocentraldb::{Object, Value};

use super::{
    start_run, Field, MovedTickets, NoteChange, Outcome, Record, Relation, Replayed, RunStart,
    TicketChange,
};
use crate::members::tests::{block_on, Repo, DEVICE_TAG};
use crate::opened::Opened;
use crate::tickets::keys::TICKETS;

thread_local! {
    /// The tickets the test's run wrote, as a run keeps them; [`run`] starts it empty.
    static MOVED: std::cell::RefCell<MovedTickets> = std::cell::RefCell::default();
}

/// Writes `replayed` as the test's run.
async fn write(opened: &Opened, replayed: super::Replayed) -> Result<(), super::ReplayError> {
    let mut moved = MOVED.with(|m| std::mem::take(&mut *m.borrow_mut()));
    let written = super::write(opened, &mut moved, replayed).await;
    MOVED.with(|m| *m.borrow_mut() = moved);
    written
}

const AT: &str = "2025-03-04T05:06:07Z";

/// Starts the test's run, with no ticket written yet.
fn run(opened: &Opened) -> String {
    MOVED.with(|m| *m.borrow_mut() = MovedTickets::default());
    block_on(start_run(
        opened,
        RunStart {
            workspace: "stream-1".to_owned(),
            replica: "uuid-1 ab".to_owned(),
            member: "m".repeat(64),
            started_at: "2026-12-01T00:00:00Z".to_owned(),
            ops: 3,
        },
    ))
    .unwrap()
}

fn record(run: &str, origin: &str, position: i64, item: &str, outcome: Outcome) -> Record {
    Record {
        run: run.to_owned(),
        origin: origin.to_owned(),
        position,
        kind: "task/item/set/title".to_owned(),
        item: item.to_owned(),
        author: Some("ana".to_owned()),
        wall_clock: Some(AT.to_owned()),
        lamport: position + 1,
        site: 1,
        key_id: None,
        sig: None,
        provenance: "unsigned".to_owned(),
        payload: Some("cGF5bG9hZA".to_owned()),
        outcome,
    }
}

fn created(v1_id: &str, title: &str) -> TicketChange {
    TicketChange {
        create: true,
        set: vec![
            ("type", Field::Text("bug".to_owned())),
            ("title", Field::Text(title.to_owned())),
        ],
        ..TicketChange::new(v1_id, "ana", AT)
    }
}

/// The objects `index` of `collection` finds with `equal`.
fn find(opened: &Opened, collection: &str, index: &str, equal: Vec<Value>) -> Vec<Object> {
    let (space, _) = &opened.spaces()[0];
    block_on(opened.find(space, collection, index, equal)).unwrap()
}

fn ticket(opened: &Opened, v1_id: &str) -> Object {
    let mut found = find(opened, TICKETS, "byV1Id", vec![Value::from(v1_id)]);
    assert_eq!(found.len(), 1, "one ticket holds the v1 id {v1_id}");
    found.remove(0)
}

fn stored(opened: &Opened, id: nocentraldb::ObjectId) -> Object {
    let (space, _) = &opened.spaces()[0];
    block_on(opened.get(space, TICKETS, id)).unwrap().unwrap()
}

fn notes(opened: &Opened, ticket: &Object) -> Vec<Object> {
    find(
        opened,
        "ticketsNote",
        "byTicket",
        vec![Value::from(ticket.id())],
    )
}

fn records(opened: &Opened, run: &str) -> Vec<Object> {
    let run: nocentraldb::ObjectId = run.parse().unwrap();
    find(opened, "migrationRecord", "byRun", vec![Value::from(run)])
}

fn tickets(opened: &Opened) -> Vec<Object> {
    find(opened, TICKETS, "byUpdatedAt", vec![])
}

fn text(object: &Object, field: &str) -> Option<String> {
    object.get::<&str>(field).unwrap().map(str::to_owned)
}

fn strings(object: &Object, field: &str) -> Vec<String> {
    let mut list: Vec<String> = object
        .get::<&[Value]>(field)
        .unwrap()
        .unwrap_or_default()
        .iter()
        .map(|v| match <&str>::try_from(v) {
            Ok(text) => text.to_owned(),
            Err(_) => nocentraldb::ObjectId::try_from(v).unwrap().to_string(),
        })
        .collect();
    list.sort();
    list
}

#[test]
fn an_items_first_op_creates_its_ticket_with_a_minted_key_its_v1_id_and_the_first_note() {
    let repo = Repo::new("replay-create");
    let opened = repo.opened();
    let run = run(&opened);

    block_on(write(
        &opened,
        Replayed {
            record: record(&run, "op-1", 0, "ab.1", Outcome::Applied),
            ticket: Some("ab.1".to_owned()),
            changes: vec![created("ab.1", "Crash")],
            notes: Vec::new(),
        },
    ))
    .unwrap();

    let t = ticket(&opened, "ab.1");
    assert_eq!(text(&t, "key"), Some(format!("{DEVICE_TAG}.1")));
    assert_eq!(text(&t, "title").as_deref(), Some("Crash"));
    assert_eq!(text(&t, "createdBy").as_deref(), Some("v1:ana"));
    assert_eq!(text(&t, "updatedBy").as_deref(), Some("v1:ana"));
    assert_eq!(text(&t, "createdAt").as_deref(), Some(AT));
    assert_eq!(text(&t, "updatedAt").as_deref(), Some(AT));
    let notes = notes(&opened, &t);
    assert_eq!(notes.len(), 1);
    assert_eq!(
        text(&notes[0], "body").as_deref(),
        Some("Moved from v1 as `ab.1`.")
    );
    assert_eq!(text(&notes[0], "createdBy").as_deref(), Some("v1:ana"));
    let records = records(&opened, &run);
    assert_eq!(records.len(), 1);
    assert_eq!(text(&records[0], "origin").as_deref(), Some("op-1"));
    assert_eq!(text(&records[0], "outcome").as_deref(), Some("applied"));
    assert_eq!(
        records[0].get::<nocentraldb::ObjectId>("ticket").unwrap(),
        Some(t.id())
    );
    assert_eq!(
        records[0]
            .get::<nocentraldb::ObjectId>("run")
            .unwrap()
            .map(|id| id.to_string()),
        Some(run)
    );
}

#[test]
fn keys_are_minted_in_the_order_items_are_first_replayed() {
    let repo = Repo::new("replay-key-order");
    let opened = repo.opened();
    let run = run(&opened);
    for (position, id) in ["ab.9", "ab.2"].iter().enumerate() {
        block_on(write(
            &opened,
            Replayed {
                record: record(&run, id, position as i64, id, Outcome::Applied),
                ticket: Some((*id).to_owned()),
                changes: vec![created(id, id)],
                notes: Vec::new(),
            },
        ))
        .unwrap();
    }
    assert_eq!(
        text(&ticket(&opened, "ab.9"), "key"),
        Some(format!("{DEVICE_TAG}.1"))
    );
    assert_eq!(
        text(&ticket(&opened, "ab.2"), "key"),
        Some(format!("{DEVICE_TAG}.2"))
    );
}

#[test]
fn an_op_with_no_effect_writes_only_its_record() {
    let repo = Repo::new("replay-no-effect");
    let opened = repo.opened();
    let run = run(&opened);
    block_on(write(
        &opened,
        Replayed {
            record: record(&run, "op-1", 0, "ab.1", Outcome::Applied),
            ticket: Some("ab.1".to_owned()),
            changes: vec![created("ab.1", "Crash")],
            notes: Vec::new(),
        },
    ))
    .unwrap();
    let before = text(&ticket(&opened, "ab.1"), "updatedAt");

    block_on(write(
        &opened,
        Replayed {
            record: record(&run, "op-2", 1, "ab.1", Outcome::NoEffect),
            ticket: Some("ab.1".to_owned()),
            changes: vec![],
            notes: Vec::new(),
        },
    ))
    .unwrap();

    let records = records(&opened, &run);
    let second = records
        .iter()
        .find(|r| text(r, "origin").as_deref() == Some("op-2"))
        .unwrap();
    assert_eq!(text(second, "outcome").as_deref(), Some("noEffect"));
    assert_eq!(text(&ticket(&opened, "ab.1"), "updatedAt"), before);
    assert_eq!(tickets(&opened).len(), 1);
}

#[test]
fn an_update_sets_and_unsets_fields_links_and_labels_and_deletes_last() {
    let repo = Repo::new("replay-update");
    let opened = repo.opened();
    let run = run(&opened);
    for (position, id) in ["ab.1", "ab.2", "ab.3"].iter().enumerate() {
        block_on(write(
            &opened,
            Replayed {
                record: record(&run, id, position as i64, id, Outcome::Applied),
                ticket: Some((*id).to_owned()),
                changes: vec![created(id, id)],
                notes: Vec::new(),
            },
        ))
        .unwrap();
    }
    let later = "2025-03-05T00:00:00Z";
    block_on(write(
        &opened,
        Replayed {
            record: record(&run, "op-4", 3, "ab.2", Outcome::Applied),
            ticket: Some("ab.2".to_owned()),
            changes: vec![TicketChange {
                set: vec![("priority", Field::Int(1))],
                unset: vec!["title"],
                parent: Some(Some("ab.1".to_owned())),
                links_added: vec![(Relation::DependsOn, "ab.3".to_owned())],
                labels_added: vec!["rfc".to_owned()],
                ..TicketChange::new("ab.2", "ben", later)
            }],
            notes: Vec::new(),
        },
    ))
    .unwrap();
    let t = ticket(&opened, "ab.2");
    assert_eq!(t.get::<i64>("priority").unwrap(), Some(1));
    assert_eq!(text(&t, "title"), None);
    assert_eq!(
        t.get::<nocentraldb::ObjectId>("parent").unwrap(),
        Some(ticket(&opened, "ab.1").id())
    );
    assert_eq!(
        strings(&t, "dependsOn"),
        [ticket(&opened, "ab.3").id().to_string()]
    );
    assert_eq!(strings(&t, "labels"), ["rfc"]);
    assert_eq!(text(&t, "updatedBy").as_deref(), Some("v1:ben"));
    assert_eq!(text(&t, "updatedAt").as_deref(), Some(later));
    assert_eq!(text(&t, "createdBy").as_deref(), Some("v1:ana"));
    let id = t.id();

    block_on(write(
        &opened,
        Replayed {
            record: record(&run, "op-5", 4, "ab.2", Outcome::Applied),
            ticket: Some("ab.2".to_owned()),
            changes: vec![TicketChange {
                set: vec![("title", Field::Text("Back".to_owned()))],
                links_removed: vec![(Relation::DependsOn, "ab.3".to_owned())],
                labels_removed: vec!["rfc".to_owned()],
                deleted: Some(true),
                ..TicketChange::new("ab.2", "ben", later)
            }],
            notes: Vec::new(),
        },
    ))
    .unwrap();
    let t = stored(&opened, id);
    assert!(t.deleted(), "deleted after its fields");
    assert_eq!(text(&t, "title").as_deref(), Some("Back"));
    assert!(strings(&t, "dependsOn").is_empty());
    assert!(strings(&t, "labels").is_empty());
}

#[test]
fn a_deleted_ticket_is_still_found_by_its_v1_id() {
    let repo = Repo::new("replay-deleted-link");
    let opened = repo.opened();
    let run = run(&opened);
    let mut deleted = created("ab.2", "Gone");
    deleted.deleted = Some(true);
    for (position, change) in [created("ab.1", "One"), deleted].into_iter().enumerate() {
        let id = change.v1_id.clone();
        block_on(write(
            &opened,
            Replayed {
                record: record(&run, &id, position as i64, &id, Outcome::Applied),
                ticket: Some(id),
                changes: vec![change],
                notes: Vec::new(),
            },
        ))
        .unwrap();
    }
    block_on(write(
        &opened,
        Replayed {
            record: record(&run, "op-3", 2, "ab.1", Outcome::Applied),
            ticket: Some("ab.1".to_owned()),
            changes: vec![TicketChange {
                links_added: vec![(Relation::Mentions, "ab.2".to_owned())],
                ..TicketChange::new("ab.1", "ana", AT)
            }],
            notes: Vec::new(),
        },
    ))
    .unwrap();
    assert_eq!(strings(&ticket(&opened, "ab.1"), "mentions").len(), 1);
}

/// The notes the test's run moved, by v1 note id.
fn moved_notes(opened: &Opened) -> std::collections::BTreeMap<String, super::MovedNote> {
    MOVED
        .with(|m| block_on(super::moved_notes(opened, &m.borrow())))
        .unwrap()
}

#[test]
fn a_moved_note_keeps_its_v1_author_and_time_and_leaves_its_ticket_as_it_was() {
    let repo = Repo::new("replay-note");
    let opened = repo.opened();
    let run = run(&opened);
    block_on(write(
        &opened,
        Replayed {
            record: record(&run, "op-1", 0, "ab.1", Outcome::Applied),
            ticket: Some("ab.1".to_owned()),
            changes: vec![created("ab.1", "Crash")],
            notes: vec![],
        },
    ))
    .unwrap();
    let later = "2025-03-05T00:00:00Z";

    block_on(write(
        &opened,
        Replayed {
            record: record(&run, "op-2", 1, "ab.1", Outcome::Applied),
            ticket: Some("ab.1".to_owned()),
            changes: vec![],
            notes: vec![NoteChange {
                body: Some("Seen on Linux too".to_owned()),
                ..NoteChange::new("op-2", "ab.1", "ben", later)
            }],
        },
    ))
    .unwrap();

    let t = ticket(&opened, "ab.1");
    let listed = notes(&opened, &t);
    assert_eq!(listed.len(), 2, "the first note and the moved one");
    let note = listed
        .iter()
        .find(|n| text(n, "body").as_deref() == Some("Seen on Linux too"))
        .expect("the moved note is on its ticket");
    assert_eq!(text(note, "createdBy").as_deref(), Some("v1:ben"));
    assert_eq!(text(note, "createdAt").as_deref(), Some(later));
    assert_eq!(
        text(&t, "updatedAt").as_deref(),
        Some(AT),
        "a note dates no ticket"
    );
    let moved = moved_notes(&opened);
    assert_eq!(moved["op-2"].ticket, "ab.1");
    assert_eq!(moved["op-2"].body, "Seen on Linux too");
    assert!(!moved["op-2"].deleted);
}

#[test]
fn a_withheld_note_is_created_deleted_with_an_empty_body_and_its_record_has_no_payload() {
    let repo = Repo::new("replay-note-withheld");
    let opened = repo.opened();
    let run = run(&opened);
    block_on(write(
        &opened,
        Replayed {
            record: record(&run, "op-1", 0, "ab.1", Outcome::Applied),
            ticket: Some("ab.1".to_owned()),
            changes: vec![created("ab.1", "Crash")],
            notes: vec![],
        },
    ))
    .unwrap();
    let mut withheld = record(&run, "op-2", 1, "ab.1", Outcome::Withheld);
    withheld.payload = None;

    block_on(write(
        &opened,
        Replayed {
            record: withheld,
            ticket: Some("ab.1".to_owned()),
            changes: vec![],
            notes: vec![NoteChange::new("op-2", "ab.1", "ben", AT)],
        },
    ))
    .unwrap();

    let t = ticket(&opened, "ab.1");
    assert_eq!(notes(&opened, &t).len(), 1, "only the first note is listed");
    let moved = moved_notes(&opened);
    assert!(moved["op-2"].deleted);
    assert_eq!(moved["op-2"].body, "");
    assert_eq!(moved["op-2"].created_by, "v1:ben");
    let records = records(&opened, &run);
    let second = records
        .iter()
        .find(|r| text(r, "origin").as_deref() == Some("op-2"))
        .unwrap();
    assert_eq!(text(second, "outcome").as_deref(), Some("withheld"));
    assert_eq!(text(second, "payload"), None);
}
