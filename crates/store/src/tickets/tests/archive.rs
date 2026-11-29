//! Archiving and unarchiving tickets (RFC 0002, "Statuses, closing and reopening"), with v1's
//! cascades: `archive` hides a closed ticket and its whole subtree, and only when every ticket
//! in it is closed or archived already; `unarchive` shows an archived ticket and every archived
//! ticket above it, never its children. Each root succeeds or fails on its own, a failing root
//! writes nothing of its subtree, and the whole batch is one change.

use super::close::{close, closing};
use super::create::{create, new, stored};
use crate::members::tests::{block_on, Repo};
use crate::opened::Opened;
use crate::tickets::{self, ArchiveReason, BatchResult, NewTicket, Ticket, TicketError};

fn changes(opened: &Opened) -> u64 {
    opened.db().sync().current().unconfirmed
}

fn archive(opened: &Opened, keys: &[&str]) -> Result<BatchResult, TicketError> {
    let keys: Vec<String> = keys.iter().map(|k| (*k).to_owned()).collect();
    block_on(tickets::archive(opened, &keys))
}

fn unarchive(opened: &Opened, keys: &[&str]) -> Result<BatchResult, TicketError> {
    let keys: Vec<String> = keys.iter().map(|k| (*k).to_owned()).collect();
    block_on(tickets::unarchive(opened, &keys))
}

fn archived_at(opened: &Opened, ticket: &Ticket) -> Option<String> {
    stored(opened, &ticket.id)
        .get::<&str>("archivedAt")
        .unwrap()
        .map(str::to_owned)
}

fn child(opened: &Opened, epic: &Ticket, title: &str) -> Ticket {
    create(
        opened,
        NewTicket {
            parent: Some(epic.key.clone()),
            ..new("feature", title)
        },
    )
}

fn cancel(opened: &Opened, ticket: &Ticket) {
    close(opened, &ticket.key, closing("Not needed", Some("canceled"))).unwrap();
}

/// An epic with one child, both closed.
fn closed_epic(opened: &Opened) -> (Ticket, Ticket) {
    let epic = create(opened, new("epic", "The epic"));
    let task = child(opened, &epic, "Its task");
    cancel(opened, &task);
    cancel(opened, &epic);
    (epic, task)
}

#[test]
fn archiving_an_epic_with_an_open_child_is_refused_and_changes_nothing() {
    let repo = Repo::new("ticket-archive-open-child");
    let opened = repo.opened();
    let epic = create(&opened, new("epic", "The epic"));
    let task = child(&opened, &epic, "Still open");
    cancel(&opened, &epic);
    let before = changes(&opened);

    let result = archive(&opened, &[&epic.key]).unwrap();

    assert_eq!(result.affected, Vec::<String>::new());
    assert_eq!(result.outcomes.len(), 1);
    assert_eq!(result.outcomes[0].id, epic.key);
    assert!(!result.outcomes[0].ok);
    assert_eq!(
        result.outcomes[0].reason,
        Some(ArchiveReason::HasOpenDescendants)
    );
    assert_eq!(changes(&opened), before, "nothing written");
    assert_eq!(archived_at(&opened, &epic), None);
    assert_eq!(archived_at(&opened, &task), None);
}

#[test]
fn archiving_a_closed_epic_archives_its_closed_children_in_one_change() {
    let repo = Repo::new("ticket-archive-cascade");
    let opened = repo.opened();
    let me = repo.list().remove(0).member;
    let (epic, task) = closed_epic(&opened);
    let before = changes(&opened);

    let result = archive(&opened, &[&epic.key]).unwrap();

    assert_eq!(changes(&opened), before + 1, "one change");
    assert_eq!(result.affected, vec![epic.key.clone(), task.key.clone()]);
    assert!(result.outcomes[0].ok);
    assert_eq!(result.outcomes[0].reason, None);
    let at = archived_at(&opened, &epic).expect("the epic is archived");
    assert_eq!(archived_at(&opened, &task).as_deref(), Some(at.as_str()));
    let stored = stored(&opened, &task.id);
    assert_eq!(stored.get::<&str>("updatedAt").unwrap(), Some(at.as_str()));
    assert_eq!(stored.get::<&str>("updatedBy").unwrap(), Some(me.as_str()));
}

#[test]
fn archiving_an_open_ticket_is_refused() {
    let repo = Repo::new("ticket-archive-open");
    let opened = repo.opened();
    let ticket = create(&opened, new("feature", "Open"));
    let before = changes(&opened);

    let result = archive(&opened, &[&ticket.key]).unwrap();

    assert_eq!(result.outcomes[0].reason, Some(ArchiveReason::NotClosed));
    assert_eq!(changes(&opened), before);
    assert_eq!(archived_at(&opened, &ticket), None);
}

#[test]
fn each_root_of_a_batch_stands_on_its_own() {
    let repo = Repo::new("ticket-archive-batch");
    let opened = repo.opened();
    let done = create(&opened, new("feature", "Done"));
    cancel(&opened, &done);
    let open = create(&opened, new("feature", "Open"));

    let result = archive(&opened, &[&done.key, &open.key, "zz.9"]).unwrap();

    let reasons: Vec<_> = result.outcomes.iter().map(|o| o.reason).collect();
    assert_eq!(
        reasons,
        vec![
            None,
            Some(ArchiveReason::NotClosed),
            Some(ArchiveReason::NotFound)
        ]
    );
    assert_eq!(result.outcomes[2].id, "zz.9");
    assert_eq!(result.affected, vec![done.key.clone()]);
}

#[test]
fn an_archived_ticket_keeps_its_archive_time_and_counts_as_closed() {
    let repo = Repo::new("ticket-archive-again");
    let opened = repo.opened();
    let (epic, task) = closed_epic(&opened);
    archive(&opened, &[&task.key]).unwrap();
    let first = archived_at(&opened, &task);

    let result = archive(&opened, &[&epic.key]).unwrap();

    assert_eq!(result.affected, vec![epic.key.clone()]);
    assert_eq!(archived_at(&opened, &task), first);
}

#[test]
fn unarchiving_a_child_unarchives_its_epic() {
    let repo = Repo::new("ticket-unarchive-up");
    let opened = repo.opened();
    let (epic, task) = closed_epic(&opened);
    let sibling = child(&opened, &epic, "Its sibling");
    cancel(&opened, &sibling);
    archive(&opened, &[&epic.key]).unwrap();
    let before = changes(&opened);

    let result = unarchive(&opened, &[&task.key]).unwrap();

    assert_eq!(changes(&opened), before + 1, "one change");
    assert_eq!(result.affected, vec![epic.key.clone(), task.key.clone()]);
    assert!(result.outcomes[0].ok);
    assert_eq!(archived_at(&opened, &task), None);
    assert_eq!(archived_at(&opened, &epic), None);
    assert!(
        archived_at(&opened, &sibling).is_some(),
        "no cascade sideways"
    );
}

#[test]
fn unarchiving_a_ticket_that_is_not_archived_is_refused() {
    let repo = Repo::new("ticket-unarchive-not");
    let opened = repo.opened();
    let ticket = create(&opened, new("feature", "Visible"));
    let before = changes(&opened);

    let result = unarchive(&opened, &[&ticket.key, "zz.9"]).unwrap();

    let reasons: Vec<_> = result.outcomes.iter().map(|o| o.reason).collect();
    assert_eq!(
        reasons,
        vec![
            Some(ArchiveReason::NotArchived),
            Some(ArchiveReason::NotFound)
        ]
    );
    assert!(result.affected.is_empty());
    assert_eq!(changes(&opened), before);
}

#[test]
fn unarchiving_an_epic_leaves_its_children_archived() {
    let repo = Repo::new("ticket-unarchive-epic");
    let opened = repo.opened();
    let (epic, task) = closed_epic(&opened);
    archive(&opened, &[&epic.key]).unwrap();

    let result = unarchive(&opened, &[&epic.key]).unwrap();

    assert_eq!(result.affected, vec![epic.key.clone()]);
    assert!(archived_at(&opened, &task).is_some());
}
