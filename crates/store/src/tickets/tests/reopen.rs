//! Reopening a ticket (RFC 0002, "Statuses, closing and reopening"): `reopen` sets `status` to
//! `open`, clears `resolution`, `replacedBy` and `closedAt`, keeps the work links, and adds the
//! reason as a note, in one change. A reason is required, and only a closed ticket reopens.

use nocentraldb::{Object, ObjectId, Value};

use super::close::{close, closing, linked};
use super::create::{create, new, stored};
use crate::members::tests::{block_on, Repo};
use crate::opened::Opened;
use crate::tickets::{self, Ticket, TicketClose, TicketError};

fn changes(opened: &Opened) -> u64 {
    opened.db().sync().current().unconfirmed
}

fn reopen(opened: &Opened, key: &str, reason: &str) -> Result<Ticket, TicketError> {
    block_on(tickets::reopen(opened, key, reason.to_owned()))
}

fn notes(opened: &Opened, id: &str) -> Vec<Object> {
    let (space, _) = &opened.spaces()[0];
    let id: ObjectId = id.parse().unwrap();
    block_on(opened.find(space, "ticketsNote", "byTicket", vec![Value::from(id)])).unwrap()
}

#[test]
fn a_reopen_clears_the_close_keeps_the_work_and_notes_the_reason_in_one_change() {
    let repo = Repo::new("ticket-reopen");
    let opened = repo.opened();
    let me = repo.list().remove(0).member;
    let ticket = linked(&opened, "Shipped");
    close(&opened, &ticket.key, closing("Shipped", None)).unwrap();
    let before = changes(&opened);

    let reopened = reopen(&opened, &ticket.key, "The fix did not hold").unwrap();

    assert_eq!(changes(&opened), before + 1, "one change");
    assert_eq!(reopened.status, "open");
    assert_eq!(reopened.resolution, None);
    assert_eq!(reopened.closed_at, None);
    assert_eq!(reopened.replaced_by, None);
    assert_eq!(reopened.work, ticket.work);
    assert_eq!(reopened.notes.len(), 1);
    assert_eq!(reopened.notes[0].body, "The fix did not hold");
    assert_eq!(reopened.notes[0].created_by.as_deref(), Some(me.as_str()));
    let noted = reopened.notes[0].created_at.clone().unwrap();
    let updated = reopened.updated_at.clone().unwrap();
    assert_eq!(noted[..19], updated[..19]);
    assert_eq!(
        stored(&opened, &ticket.id)
            .get::<&str>("updatedBy")
            .unwrap(),
        Some(me.as_str())
    );
}

#[test]
fn a_reopen_clears_the_replacement() {
    let repo = Repo::new("ticket-reopen-replaced");
    let opened = repo.opened();
    let ticket = create(&opened, new("feature", "Duplicate"));
    let other = create(&opened, new("feature", "The original"));
    let replaced = TicketClose {
        replaced_by: Some(other.key.clone()),
        ..closing("Duplicate", Some("replaced"))
    };
    close(&opened, &ticket.key, replaced).unwrap();

    let reopened = reopen(&opened, &ticket.key, "Not a duplicate after all").unwrap();

    assert_eq!(reopened.replaced_by, None);
    let stored = stored(&opened, &ticket.id);
    assert_eq!(stored.get::<ObjectId>("replacedBy").unwrap(), None);
    assert_eq!(stored.get::<&str>("resolution").unwrap(), None);
    assert_eq!(stored.get::<&str>("closedAt").unwrap(), None);
}

#[test]
fn a_reopen_without_a_reason_is_refused_and_writes_nothing() {
    let repo = Repo::new("ticket-reopen-reason");
    let opened = repo.opened();
    let ticket = linked(&opened, "Shipped");
    close(&opened, &ticket.key, closing("Shipped", None)).unwrap();
    let before = changes(&opened);

    for reason in ["", " \n"] {
        assert_eq!(
            reopen(&opened, &ticket.key, reason),
            Err(TicketError::Missing { field: "reason" })
        );
    }
    assert_eq!(changes(&opened), before);
    assert!(notes(&opened, &ticket.id).is_empty());
}

#[test]
fn only_a_closed_ticket_reopens() {
    let repo = Repo::new("ticket-reopen-open");
    let opened = repo.opened();
    let ticket = create(&opened, new("feature", "Open"));
    let before = changes(&opened);

    assert_eq!(
        reopen(&opened, &ticket.key, "Again"),
        Err(TicketError::NotClosed {
            key: ticket.key.clone()
        })
    );
    assert_eq!(changes(&opened), before);
    assert!(notes(&opened, &ticket.id).is_empty());
}
