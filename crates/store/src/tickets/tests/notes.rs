//! Notes on a ticket (RFC 0002, "Notes"): `note` adds append-only text to a ticket, with the
//! member the database runs as and the instant it was written, and `show` lists a ticket's notes
//! oldest first through `byTicket`; a reply names a note of the same ticket.

use super::create::{create, new};
use crate::members::tests::{block_on, Repo};
use crate::opened::Opened;
use crate::tickets::{self, NewNote, Note};

/// Adds a note with `body` to the ticket `ticket`, answering `reply_to` when it is given.
fn note(opened: &Opened, ticket: &str, body: &str, reply_to: Option<&str>) -> Note {
    block_on(tickets::note(
        opened,
        NewNote {
            ticket: ticket.to_owned(),
            body: body.to_owned(),
            reply_to: reply_to.map(str::to_owned),
        },
    ))
    .unwrap()
}

#[test]
fn a_ticket_lists_its_notes_oldest_first() {
    let repo = Repo::new("ticket-notes-order");
    let opened = repo.opened();
    let ticket = create(&opened, new("question", "A question"));
    let other = create(&opened, new("chore", "Another ticket"));
    let me = repo.list().remove(0).member;

    let mut written = Vec::new();
    for n in 0..5 {
        written.push(note(&opened, &ticket.key, &format!("Note {n}"), None));
        note(&opened, &other.id, &format!("Elsewhere {n}"), None);
    }
    let shown = block_on(tickets::show(&opened, &ticket.key)).unwrap();

    assert_eq!(shown.notes, written);
    let bodies: Vec<&str> = shown.notes.iter().map(|n| n.body.as_str()).collect();
    assert_eq!(bodies, ["Note 0", "Note 1", "Note 2", "Note 3", "Note 4"]);
    for n in &shown.notes {
        assert_eq!(n.created_by.as_deref(), Some(me.as_str()));
        assert_eq!(n.reply_to, None);
        assert!(n.created_at.is_some());
    }
}
