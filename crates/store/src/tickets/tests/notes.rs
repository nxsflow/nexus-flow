//! Notes on a ticket (RFC 0002, "Notes"): `note` adds append-only text to a ticket, with the
//! member the database runs as and the instant it was written, and `show` lists a ticket's notes
//! oldest first through `byTicket`; a reply names a note of the same ticket.

use super::create::{create, new};
use crate::members::tests::{block_on, Repo};
use crate::opened::Opened;
use crate::tickets::{self, NewNote, Note, TicketError};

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

#[test]
fn a_note_answers_a_note_of_its_own_ticket() {
    let repo = Repo::new("ticket-notes-reply");
    let opened = repo.opened();
    let ticket = create(&opened, new("question", "A question"));
    let asked = note(&opened, &ticket.key, "Which option?", None);

    let answer = note(&opened, &ticket.key, "Option a", Some(&asked.id));

    assert_eq!(answer.reply_to.as_deref(), Some(asked.id.as_str()));
    let shown = block_on(tickets::show(&opened, &ticket.key)).unwrap();
    assert_eq!(shown.notes, [asked, answer]);
}

#[test]
fn a_reply_to_a_note_of_another_ticket_is_refused_and_writes_nothing() {
    let repo = Repo::new("ticket-notes-reply-other");
    let opened = repo.opened();
    let ticket = create(&opened, new("question", "A question"));
    let other = create(&opened, new("chore", "Another ticket"));
    let elsewhere = note(&opened, &other.key, "On the other ticket", None);

    let refused = block_on(tickets::note(
        &opened,
        NewNote {
            ticket: ticket.key.clone(),
            body: "An answer".to_owned(),
            reply_to: Some(elsewhere.id.clone()),
        },
    ));

    assert_eq!(
        refused,
        Err(TicketError::ReplyToOtherTicket {
            note: elsewhere.id.clone(),
            ticket: ticket.key.clone(),
        })
    );
    let shown = block_on(tickets::show(&opened, &ticket.key)).unwrap();
    assert!(shown.notes.is_empty());
}

#[test]
fn a_reply_to_a_note_the_space_does_not_hold_is_note_not_found() {
    let repo = Repo::new("ticket-notes-reply-unknown");
    let opened = repo.opened();
    let ticket = create(&opened, new("question", "A question"));
    let unknown = "0123456789abcdef0123456789abcdef";

    for text in [unknown, "no id", ticket.id.as_str()] {
        let refused = block_on(tickets::note(
            &opened,
            NewNote {
                ticket: ticket.key.clone(),
                body: "An answer".to_owned(),
                reply_to: Some(text.to_owned()),
            },
        ));
        assert_eq!(
            refused,
            Err(TicketError::NoteNotFound {
                note: text.to_owned()
            })
        );
    }
}
