//! What `list` reads (NXS-284): a list filtered by status or type reads its tickets through
//! `byStatus` and `byType` with `archivedAt` unset (RFC 0002, "Indexes"), so it reads no ticket
//! it does not list. The SDK counts no reads; in the store's own tests its reads by id and
//! through an index note the objects they return ([`crate::read::read`]).

use std::collections::BTreeSet;

use super::close::{close, closing};
use super::create::{create, new};
use crate::members::tests::{block_on, Repo};
use crate::opened::Opened;
use crate::read::read;
use crate::tickets::keys::TICKETS;
use crate::tickets::{self, Ticket, TicketQuery};

/// Two open bugs, an open chore, a canceled chore and a canceled feature.
fn tickets(opened: &Opened) -> Vec<Ticket> {
    let tickets = vec![
        create(opened, new("bug", "Bug one")),
        create(opened, new("bug", "Bug two")),
        create(opened, new("chore", "Open chore")),
        create(opened, new("chore", "Canceled chore")),
        create(opened, new("feature", "Canceled feature")),
    ];
    for ticket in &tickets[3..] {
        close(
            opened,
            &ticket.key,
            closing("Not needed.", Some("canceled")),
        )
        .unwrap();
    }
    tickets
}

/// The keys `query` lists, and the ids of the tickets the list read.
fn listed(opened: &Opened, query: TicketQuery) -> (Vec<String>, BTreeSet<String>) {
    read(TICKETS);
    let page = block_on(tickets::list(opened, query)).unwrap();
    let keys = page.items.into_iter().map(|t| t.key).collect();
    (keys, read(TICKETS))
}

/// The ids of `tickets`.
fn ids<'a>(tickets: impl IntoIterator<Item = &'a Ticket>) -> BTreeSet<String> {
    tickets.into_iter().map(|t| t.id.clone()).collect()
}

#[test]
fn a_list_filtered_by_status_reads_only_its_tickets() {
    let repo = Repo::new("ticket-list-reads-status");
    let opened = repo.opened();
    let made = tickets(&opened);

    let (keys, read) = listed(
        &opened,
        TicketQuery {
            status: Some("closed".to_owned()),
            ..TicketQuery::default()
        },
    );

    assert_eq!(keys, [made[3].key.clone(), made[4].key.clone()]);
    assert_eq!(read, ids(&made[3..]), "the two closed tickets only");
}

#[test]
fn a_list_filtered_by_type_reads_only_its_tickets() {
    let repo = Repo::new("ticket-list-reads-type");
    let opened = repo.opened();
    let made = tickets(&opened);

    let (keys, read) = listed(
        &opened,
        TicketQuery {
            types: vec!["chore".to_owned()],
            ..TicketQuery::default()
        },
    );

    assert_eq!(keys, [made[2].key.clone(), made[3].key.clone()]);
    assert_eq!(read, ids(&made[2..4]), "the two chores only");
}

#[test]
fn a_list_filtered_by_status_and_type_reads_only_its_tickets() {
    let repo = Repo::new("ticket-list-reads-both");
    let opened = repo.opened();
    let made = tickets(&opened);

    let (keys, read) = listed(
        &opened,
        TicketQuery {
            status: Some("open".to_owned()),
            types: vec!["bug".to_owned(), "chore".to_owned()],
            ..TicketQuery::default()
        },
    );

    assert_eq!(
        keys,
        [
            made[0].key.clone(),
            made[1].key.clone(),
            made[2].key.clone()
        ]
    );
    assert_eq!(read, ids(&made[..3]), "the three open bugs and chores only");
}

#[test]
fn a_filtered_list_leaves_out_an_archived_ticket() {
    let repo = Repo::new("ticket-list-reads-archived");
    let opened = repo.opened();
    let made = tickets(&opened);
    block_on(tickets::archive(&opened, &[made[4].key.clone()])).unwrap();

    let (keys, read) = listed(
        &opened,
        TicketQuery {
            status: Some("closed".to_owned()),
            ..TicketQuery::default()
        },
    );

    assert_eq!(keys, [made[3].key.clone()]);
    assert_eq!(read, ids(&made[3..4]), "the archived feature is not read");
}
