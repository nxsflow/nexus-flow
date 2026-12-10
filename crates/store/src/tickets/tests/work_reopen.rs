//! A PR closed without merge reopens its ticket (RFC 0002, "Work links"; GENESIS.md): recording
//! a PR `closed` on a ticket closed as done, when none of its other work links is an open or
//! merged PR, a branch or an artifact, sets it `open` in the same change, clears its resolution,
//! replacement and closing time, and adds a note that names the PR.

use nocentraldb::{Object, ObjectId, Value};

use super::create::{create, new};
use super::work::{link, pr};
use crate::members::tests::{block_on, Repo};
use crate::opened::Opened;
use crate::tickets::keys::TICKETS;
use crate::tickets::{NewWork, Ticket};

const URL: &str = "https://github.com/o/r/pull/7";

/// Closes the ticket `id` as `resolution`, as `nxs ticket close` will (NEX-113).
fn close(opened: &Opened, id: &str, resolution: &str) {
    let (space, _) = &opened.spaces()[0];
    let id: ObjectId = id.parse().unwrap();
    block_on(opened.write(space, |w| {
        w.update(
            TICKETS,
            id,
            [
                ("status", Value::from("closed")),
                ("resolution", Value::from(resolution)),
                ("closedAt", Value::from("2026-11-28T09:00:00Z")),
                ("closingComment", Value::from("Shipped")),
            ],
        )?;
        Ok(())
    }))
    .unwrap();
}

/// The notes on the ticket `id`.
fn notes(opened: &Opened, id: &str) -> Vec<Object> {
    let (space, _) = &opened.spaces()[0];
    let id: ObjectId = id.parse().unwrap();
    block_on(opened.find(space, "ticketsNote", "byTicket", vec![Value::from(id)])).unwrap()
}

fn closed(url: &str) -> NewWork {
    NewWork {
        state: Some("closed".to_owned()),
        ..pr(url)
    }
}

/// A done ticket with an open PR at [`URL`] and `others` linked besides.
fn done_with(opened: &Opened, others: Vec<NewWork>) -> Ticket {
    let ticket = create(opened, new("feature", "Shipped"));
    link(opened, &ticket.key, pr(URL));
    for other in others {
        link(opened, &ticket.key, other);
    }
    close(opened, &ticket.id, "done");
    ticket
}

#[test]
fn closing_the_only_pr_of_a_done_ticket_reopens_it_with_a_note_naming_the_pr() {
    let repo = Repo::new("ticket-work-reopen");
    let opened = repo.opened();
    let me = repo.list().remove(0).member;
    let ticket = done_with(&opened, Vec::new());

    let reopened = link(&opened, &ticket.key, closed(URL));

    assert_eq!(reopened.status, "open");
    assert_eq!(reopened.resolution, None);
    assert_eq!(reopened.closed_at, None);
    assert_eq!(reopened.replaced_by, None);
    assert_eq!(reopened.work[0].state.as_deref(), Some("closed"));
    let notes = notes(&opened, &ticket.id);
    assert_eq!(notes.len(), 1);
    let body = notes[0].get::<&str>("body").unwrap().unwrap();
    assert!(body.contains(URL), "{body}");
    assert_eq!(
        notes[0].get::<&str>("createdBy").unwrap(),
        Some(me.as_str())
    );
    assert_eq!(
        notes[0].get::<ObjectId>("ticket").unwrap(),
        ticket.id.parse().ok()
    );
    let noted = notes[0].get::<&str>("createdAt").unwrap().unwrap();
    let updated = reopened.updated_at.expect("a time");
    assert_eq!(noted[..19], updated[..19]);
}

#[test]
fn a_done_ticket_that_other_work_still_holds_is_not_reopened() {
    let repo = Repo::new("ticket-work-held");
    let opened = repo.opened();
    let merged = NewWork {
        state: Some("merged".to_owned()),
        ..pr("https://github.com/o/r/pull/8")
    };
    let artifact = NewWork {
        artifact: Some("https://example.com/post".to_owned()),
        ..NewWork::default()
    };
    let branch = NewWork {
        branch: Some("zy.1-shipped".to_owned()),
        ..NewWork::default()
    };
    let open = pr("https://github.com/o/r/pull/9");

    for (name, other) in [
        ("merged", merged),
        ("artifact", artifact),
        ("branch", branch),
        ("open", open),
    ] {
        let ticket = done_with(&opened, vec![other]);

        let linked = link(&opened, &ticket.key, closed(URL));

        assert_eq!(linked.status, "closed", "{name}");
        assert_eq!(linked.resolution.as_deref(), Some("done"), "{name}");
        assert!(notes(&opened, &ticket.id).is_empty(), "{name}");
    }
}

#[test]
fn a_done_ticket_whose_other_prs_are_closed_too_is_reopened() {
    let repo = Repo::new("ticket-work-other-closed");
    let opened = repo.opened();
    let ticket = done_with(&opened, vec![closed("https://github.com/o/r/pull/8")]);

    let reopened = link(&opened, &ticket.key, closed(URL));

    assert_eq!(reopened.status, "open");
    assert_eq!(notes(&opened, &ticket.id).len(), 1);
}

#[test]
fn a_closed_pr_leaves_an_open_or_canceled_ticket_as_it_is() {
    let repo = Repo::new("ticket-work-not-done");
    let opened = repo.opened();
    let open = create(&opened, new("feature", "Open"));
    link(&opened, &open.key, pr(URL));
    let canceled = done_with(&opened, Vec::new());
    close(&opened, &canceled.id, "canceled");

    let still_open = link(&opened, &open.key, closed(URL));
    let still_canceled = link(&opened, &canceled.key, closed(URL));

    assert_eq!(still_open.status, "open");
    assert_eq!(still_open.updated_at, open.updated_at);
    assert_eq!(still_canceled.status, "closed");
    assert_eq!(still_canceled.resolution.as_deref(), Some("canceled"));
    assert!(notes(&opened, &open.id).is_empty());
    assert!(notes(&opened, &canceled.id).is_empty());
}

#[test]
fn only_recording_the_state_closed_reopens_a_ticket() {
    let repo = Repo::new("ticket-work-only-closed");
    let opened = repo.opened();
    let ticket = create(&opened, new("feature", "Closed before"));
    link(&opened, &ticket.key, closed(URL));
    close(&opened, &ticket.id, "done");
    let branch = NewWork {
        branch: Some("zy.1-closed-before".to_owned()),
        ..pr(URL)
    };

    let linked = link(&opened, &ticket.key, branch);

    assert_eq!(linked.status, "closed");
    assert!(notes(&opened, &ticket.id).is_empty());
}

/// A note's `createdAt` is to the microsecond, as every note's is, so `byTicket` lists it in the
/// order of the notes written in the same second; the ticket's `updatedAt` is the same instant
/// to the second.
#[test]
fn the_reopen_note_is_timed_to_the_microsecond_like_every_note() {
    let repo = Repo::new("ticket-work-reopen-time");
    let opened = repo.opened();
    let ticket = done_with(&opened, Vec::new());

    let reopened = link(&opened, &ticket.key, closed(URL));

    let shown = crate::tickets::show(&opened, &ticket.key);
    let note = block_on(shown).unwrap().notes.remove(0);
    let created = note.created_at.expect("a time");
    let updated = reopened.updated_at.expect("a time");
    assert_eq!(created.len(), 27, "{created}");
    assert_eq!(created[..19], updated[..19]);
    assert_eq!(&created[19..20], ".");
}
