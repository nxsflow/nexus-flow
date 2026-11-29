//! Claiming a ticket (RFC 0002, "Statuses, closing and reopening", "Who holds a ticket"): `claim`
//! sets `status` to `in_progress` and `assignee` to the member the database runs as, or to the
//! identity the writer gives, in one change with `updatedAt` and `updatedBy`. A holder is a
//! member, a person, or text that only the move from v1 writes.

use nocentraldb::{ObjectId, Value};

use super::close::{close, closing, linked};
use super::create::{create, new};
use crate::members::tests::{block_on, Repo};
use crate::opened::Opened;
use crate::tickets::keys::TICKETS;
use crate::tickets::{self, Holder, Ticket, TicketError};

fn changes(opened: &Opened) -> u64 {
    opened.db().sync().current().unconfirmed
}

fn claim(opened: &Opened, key: &str, assignee: Option<&str>) -> Result<Ticket, TicketError> {
    block_on(tickets::claim(opened, key, assignee.map(str::to_owned)))
}

fn holder(kind: &str, id: &str, role: Option<&str>) -> Holder {
    Holder {
        kind: kind.to_owned(),
        id: id.to_owned(),
        role: role.map(str::to_owned),
    }
}

#[test]
fn a_claim_takes_the_ticket_for_the_member_it_runs_as_in_one_change() {
    let repo = Repo::new("ticket-claim");
    let opened = repo.opened();
    let me = repo.list().remove(0).member;
    let ticket = create(&opened, new("feature", "Claimed"));
    let before = changes(&opened);

    let claimed = claim(&opened, &ticket.key, None).unwrap();

    assert_eq!(changes(&opened), before + 1, "one change");
    assert_eq!(claimed.status, "in_progress");
    assert_eq!(claimed.assignee, Some(holder("member", &me, Some("owner"))));
    assert!(claimed.updated_at.is_some());
}

#[test]
fn a_claim_takes_the_ticket_for_the_identity_given() {
    let repo = Repo::new("ticket-claim-assignee");
    let opened = repo.opened();
    let account = repo.list().remove(0).account;
    let ticket = create(&opened, new("feature", "Claimed"));

    let claimed = claim(&opened, &ticket.key, Some(&format!("account:{account}"))).unwrap();

    assert_eq!(claimed.status, "in_progress");
    assert_eq!(
        claimed.assignee,
        Some(holder("person", &account, Some("owner")))
    );
}

#[test]
fn a_claim_refuses_an_assignee_without_a_prefix_and_writes_nothing() {
    let repo = Repo::new("ticket-claim-identity");
    let opened = repo.opened();
    let ticket = create(&opened, new("feature", "Claimed"));
    let before = changes(&opened);

    for text in ["carsten", "member:", "account: "] {
        assert_eq!(
            claim(&opened, &ticket.key, Some(text)),
            Err(TicketError::NotAnIdentity {
                text: text.to_owned()
            })
        );
    }
    assert_eq!(changes(&opened), before);
}

#[test]
fn a_closed_ticket_is_reopened_before_it_is_claimed() {
    let repo = Repo::new("ticket-claim-closed");
    let opened = repo.opened();
    let ticket = linked(&opened, "Shipped");
    close(&opened, &ticket.key, closing("Shipped", None)).unwrap();
    let before = changes(&opened);

    assert_eq!(
        claim(&opened, &ticket.key, None),
        Err(TicketError::Closed {
            key: ticket.key.clone()
        })
    );
    assert_eq!(changes(&opened), before);
}

#[test]
fn a_holder_without_either_prefix_is_text() {
    let repo = Repo::new("ticket-holder-text");
    let opened = repo.opened();
    let ticket = create(&opened, new("feature", "Moved"));
    let (space, _) = &opened.spaces()[0];
    let id: ObjectId = ticket.id.parse().unwrap();
    // Only the move from v1 writes a free-text assignee.
    block_on(opened.write(space, |w| {
        w.update(TICKETS, id, [("assignee", Value::from("carsten"))])?;
        Ok(())
    }))
    .unwrap();

    let shown = block_on(tickets::show(&opened, &ticket.key)).unwrap();

    assert_eq!(shown.assignee, Some(holder("text", "carsten", None)));
}
