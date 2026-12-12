//! NXS-427: the import's writes and what it reads back. A ticket is created with its key, its
//! Linear identifier in `v1Id`, its Linear author and times and its first note; edges, work links
//! and notes are added to it by identifier; [`held`] reads it all back, so a second import writes
//! only what is missing.

use nocentraldb::{Object, Value};

use super::{create, held, link, note, work, LinkChange, NewNote, NewTicket, NewWork, WorkKind};
use crate::members::tests::{block_on, Repo, DEVICE_TAG};
use crate::migration::replay::Field;
use crate::opened::Opened;
use crate::tickets::keys::TICKETS;

fn new_ticket(identifier: &str, key: &str) -> NewTicket {
    NewTicket {
        identifier: identifier.to_owned(),
        key: key.to_owned(),
        fields: vec![
            ("type", Field::Text("chore".to_owned())),
            ("title", Field::Text(format!("Ticket {identifier}"))),
            ("status", Field::Text("closed".to_owned())),
            ("resolution", Field::Text("done".to_owned())),
            ("priority", Field::Int(1)),
        ],
        labels: vec!["rfc".to_owned()],
        created_at: "2026-11-01T10:00:00.000Z".to_owned(),
        updated_at: "2026-11-02T10:00:00.000Z".to_owned(),
        by: "linear:Carsten Koch".to_owned(),
        first_note: format!("Imported from Linear as `{identifier}`."),
    }
}

fn find(opened: &Opened, collection: &str, index: &str, equal: Vec<Value>) -> Vec<Object> {
    let (space, _) = &opened.spaces()[0];
    block_on(opened.find(space, collection, index, equal)).unwrap()
}

fn ticket(opened: &Opened, identifier: &str) -> Object {
    let mut found = find(opened, TICKETS, "byV1Id", vec![Value::from(identifier)]);
    assert_eq!(found.len(), 1);
    found.remove(0)
}

fn text(object: &Object, field: &str) -> Option<String> {
    object.get::<&str>(field).unwrap().map(str::to_owned)
}

fn ids(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| (*s).to_owned()).collect()
}

#[test]
fn a_ticket_is_created_with_its_key_identifier_author_times_and_first_note() {
    let repo = Repo::new("linear-create");
    let opened = repo.opened();

    block_on(create(&opened, &new_ticket("NXS-7", "nx.7"))).unwrap();

    let t = ticket(&opened, "NXS-7");
    assert_eq!(text(&t, "key").as_deref(), Some("nx.7"));
    assert_eq!(text(&t, "title").as_deref(), Some("Ticket NXS-7"));
    assert_eq!(text(&t, "resolution").as_deref(), Some("done"));
    assert_eq!(t.get::<i64>("priority").unwrap(), Some(1));
    assert_eq!(
        text(&t, "createdBy").as_deref(),
        Some("linear:Carsten Koch")
    );
    assert_eq!(
        text(&t, "updatedBy").as_deref(),
        Some("linear:Carsten Koch")
    );
    assert_eq!(
        text(&t, "createdAt").as_deref(),
        Some("2026-11-01T10:00:00.000Z")
    );
    assert_eq!(
        text(&t, "updatedAt").as_deref(),
        Some("2026-11-02T10:00:00.000Z")
    );
    let notes = find(
        &opened,
        "ticketsNote",
        "byTicket",
        vec![Value::from(t.id())],
    );
    assert_eq!(notes.len(), 1);
    assert_eq!(
        text(&notes[0], "body").as_deref(),
        Some("Imported from Linear as `NXS-7`.")
    );
    assert_eq!(
        text(&notes[0], "createdBy").as_deref(),
        Some("linear:Carsten Koch")
    );
}

#[test]
fn edges_work_and_notes_are_added_by_identifier_and_read_back() {
    let repo = Repo::new("linear-held");
    let opened = repo.opened();
    for (id, key) in [("NXS-1", "nx.1"), ("NXS-2", "nx.2"), ("NXS-3", "nx.3")] {
        block_on(create(&opened, &new_ticket(id, key))).unwrap();
    }

    block_on(link(
        &opened,
        &LinkChange {
            identifier: "NXS-2".to_owned(),
            parent: Some("NXS-1".to_owned()),
            depends_on: ids(&["NXS-3"]),
            mentions: ids(&["NXS-1", "NXS-3"]),
            replaced_by: Some("NXS-3".to_owned()),
        },
    ))
    .unwrap();
    block_on(work(
        &opened,
        &NewWork {
            identifier: "NXS-2".to_owned(),
            kind: WorkKind::Pr,
            url: Some("https://github.com/acme/w/pull/4".to_owned()),
            branch: None,
            commit: Some("abc".to_owned()),
            at: "2026-11-03T10:00:00Z".to_owned(),
        },
    ))
    .unwrap();
    block_on(work(
        &opened,
        &NewWork {
            identifier: "NXS-2".to_owned(),
            kind: WorkKind::Branch,
            url: None,
            branch: Some("main".to_owned()),
            commit: Some("def".to_owned()),
            at: "2026-11-03T10:00:00Z".to_owned(),
        },
    ))
    .unwrap();
    let question = NewNote {
        identifier: "NXS-2".to_owned(),
        body: "Question?".to_owned(),
        created_at: "2026-11-04T10:00:00.000Z".to_owned(),
        by: "linear:unknown".to_owned(),
        reply_to: None,
    };
    block_on(note(&opened, &question)).unwrap();
    block_on(note(
        &opened,
        &NewNote {
            body: "Answer.".to_owned(),
            created_at: "2026-11-05T10:00:00.000Z".to_owned(),
            reply_to: Some((question.created_at.clone(), question.body.clone())),
            ..question.clone()
        },
    ))
    .unwrap();

    let held = block_on(held(
        &opened,
        &ids(&["NXS-1", "NXS-2", "NXS-3", "NXS-4"]),
        &ids(&["nx.1", "nx.4"]),
        "nx",
    ))
    .unwrap();

    assert_eq!(held.tickets.len(), 3, "NXS-4 is not in the space");
    let two = &held.tickets["NXS-2"];
    assert_eq!(two.key, "nx.2");
    assert_eq!(two.fields["type"], "chore");
    assert_eq!(two.fields["status"], "closed");
    assert_eq!(two.fields["resolution"], "done");
    assert_eq!(two.fields["priority"], "1");
    assert_eq!(two.parent.as_deref(), Some("NXS-1"));
    assert_eq!(two.depends_on, ["NXS-3".to_owned()].into());
    assert_eq!(
        two.mentions,
        ["NXS-1".to_owned(), "NXS-3".to_owned()].into()
    );
    assert_eq!(two.replaced_by.as_deref(), Some("NXS-3"));
    assert_eq!(
        two.work,
        [
            "https://github.com/acme/w/pull/4".to_owned(),
            "main@def".to_owned()
        ]
        .into()
    );
    assert!(two
        .notes
        .contains(&("2026-11-05T10:00:00.000Z".to_owned(), "Answer.".to_owned())));
    assert_eq!(two.notes.len(), 3, "the first note and the two comments");
    assert_eq!(held.keys.get("nx.1"), Some(&Some("NXS-1".to_owned())));
    assert!(!held.keys.contains_key("nx.4"));
    assert!(!held.tag_held);

    let t = ticket(&opened, "NXS-2");
    let notes = find(
        &opened,
        "ticketsNote",
        "byTicket",
        vec![Value::from(t.id())],
    );
    let answer = notes
        .iter()
        .find(|n| text(n, "body").as_deref() == Some("Answer."))
        .unwrap();
    let asked = notes
        .iter()
        .find(|n| text(n, "body").as_deref() == Some("Question?"))
        .unwrap();
    assert_eq!(
        answer.get::<nocentraldb::ObjectId>("replyTo").unwrap(),
        Some(asked.id())
    );
    let works = find(
        &opened,
        "ticketsWork",
        "byTicket",
        vec![Value::from(t.id())],
    );
    let pr = works
        .iter()
        .find(|w| text(w, "kind").as_deref() == Some("pr"))
        .unwrap();
    assert_eq!(text(pr, "state").as_deref(), Some("merged"));
    assert_eq!(text(pr, "commit").as_deref(), Some("abc"));
    assert!(text(pr, "createdBy").is_some_and(|by| by.len() == 64));
}

#[test]
fn a_key_a_ticket_created_in_nexus_flow_holds_is_read_without_identifier() {
    let repo = Repo::new("linear-key");
    let opened = repo.opened();
    let (space, _) = &opened.spaces()[0];
    block_on(opened.write(space, |w| {
        w.create(
            TICKETS,
            [
                ("key", Value::from("nx.1")),
                ("type", Value::from("chore")),
                ("title", Value::from("Made here")),
                ("status", Value::from("open")),
            ],
        )?;
        Ok(())
    }))
    .unwrap();

    let held = block_on(held(&opened, &ids(&["NXS-1"]), &ids(&["nx.1"]), "nx")).unwrap();

    assert!(held.tickets.is_empty());
    assert_eq!(held.keys.get("nx.1"), Some(&None));
}

#[test]
fn a_tag_a_member_holds_is_reported() {
    let repo = Repo::new("linear-tag");
    let opened = repo.opened();

    let held = block_on(held(&opened, &[], &[], DEVICE_TAG)).unwrap();

    assert!(held.tag_held);
}
