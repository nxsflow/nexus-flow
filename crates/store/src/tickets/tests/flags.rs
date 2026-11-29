//! The flags that read who holds a ticket (RFC 0002, "Derived state", "Who holds a ticket"): an
//! in-progress ticket whose assignee is a member that is no longer one carries `holder_gone`, so a
//! ticket nobody works on does not stay in progress unnoticed (NEX-29).

use nocentraldb::Value;

use super::create::{create, new};
use crate::members::tests::{block_on, Repo};
use crate::opened::Opened;
use crate::tickets::{self, NewTicket, Ticket};

/// A ticket held by `assignee`, with the status `status`.
fn held(opened: &Opened, assignee: &str, status: &str) -> Ticket {
    let ticket = create(
        opened,
        NewTicket {
            assignee: Some(assignee.to_owned()),
            ..new("feature", "Held")
        },
    );
    let (space, _) = &opened.spaces()[0];
    let id = ticket.id.parse().unwrap();
    block_on(opened.write(space, |w| {
        w.update("ticketsTicket", id, [("status", Value::from(status))])?;
        Ok(())
    }))
    .unwrap();
    ticket
}

fn flags(opened: &Opened, ticket: &Ticket) -> Vec<String> {
    block_on(tickets::show(opened, &ticket.key))
        .unwrap()
        .derived
        .flags
}

#[test]
fn an_in_progress_ticket_whose_member_was_removed_carries_holder_gone() {
    let repo = Repo::new("ticket-holder-gone");
    let coder = repo.add(&repo.agent("coder"), "coder", None).unwrap();
    let opened = repo.opened();
    let holder = format!("member:{}", coder.member);
    let started = held(&opened, &holder, "in_progress");
    let open = held(&opened, &holder, "open");
    let device = repo.list().remove(0);
    let person = held(
        &opened,
        &format!("account:{}", device.account),
        "in_progress",
    );

    assert!(flags(&opened, &started).is_empty(), "its member holds it");

    block_on(crate::members::remove(&opened, &coder.member)).unwrap();
    let opened = repo.opened();

    assert_eq!(flags(&opened, &started), ["holder_gone"]);
    assert!(
        flags(&opened, &open).is_empty(),
        "an open ticket is held by nobody working on it"
    );
    assert!(flags(&opened, &person).is_empty(), "a person is no member");
}
