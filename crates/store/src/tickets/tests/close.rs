//! Closing a ticket (RFC 0002, "Statuses, closing and reopening"): `close` takes a reason for
//! every close and a resolution, `done` by default; `done` needs a work link on the ticket and
//! `replaced` the ticket that carries the work on. One change writes `status`, `resolution`, the
//! reason as `closingComment`, `closedAt`, `updatedAt` and `updatedBy`. A refusal writes nothing.

use nocentraldb::ObjectId;

use super::create::{create, new, stored};
use super::work::{link, pr};
use crate::members::tests::{block_on, Repo};
use crate::opened::Opened;
use crate::tickets::keys::KeyError;
use crate::tickets::{self, Ticket, TicketClose, TicketError};

/// The changes this member made that no relay has confirmed: every change it wrote, offline.
fn changes(opened: &Opened) -> u64 {
    opened.db().sync().current().unconfirmed
}

pub(super) fn close(opened: &Opened, key: &str, close: TicketClose) -> Result<Ticket, TicketError> {
    block_on(tickets::close(opened, key, close))
}

/// A close with `reason` and the resolution `resolution`, or the default when `None`.
pub(super) fn closing(reason: &str, resolution: Option<&str>) -> TicketClose {
    TicketClose {
        reason: reason.to_owned(),
        resolution: resolution.map(str::to_owned),
        replaced_by: None,
    }
}

/// A ticket with an open PR, which `done` accepts.
pub(super) fn linked(opened: &Opened, title: &str) -> Ticket {
    let ticket = create(opened, new("feature", title));
    link(opened, &ticket.key, pr("https://github.com/o/r/pull/7"))
}

fn text(opened: &Opened, id: &str, field: &str) -> Option<String> {
    stored(opened, id)
        .get::<&str>(field)
        .unwrap()
        .map(str::to_owned)
}

#[test]
fn a_close_writes_status_resolution_comment_and_times_in_one_change() {
    let repo = Repo::new("ticket-close");
    let opened = repo.opened();
    let me = repo.list().remove(0).member;
    let ticket = linked(&opened, "Shipped");
    let before = changes(&opened);

    let closed = close(&opened, &ticket.key, closing("Shipped in #7", None)).unwrap();

    assert_eq!(changes(&opened), before + 1, "one change");
    assert_eq!(closed.status, "closed");
    assert_eq!(closed.resolution.as_deref(), Some("done"));
    assert_eq!(closed.closing_comment.as_deref(), Some("Shipped in #7"));
    assert_eq!(closed.derived.done, Some(true));
    let closed_at = closed.closed_at.clone().expect("a close time");
    assert_eq!(closed.updated_at.as_deref(), Some(closed_at.as_str()));
    assert_eq!(text(&opened, &ticket.id, "updatedBy"), Some(me));
    assert_eq!(closed.created_at, ticket.created_at);
}

#[test]
fn a_close_without_a_reason_is_refused_and_writes_nothing() {
    let repo = Repo::new("ticket-close-reason");
    let opened = repo.opened();
    let ticket = linked(&opened, "No reason");
    let before = changes(&opened);

    for reason in ["", "  \n"] {
        let refused = close(&opened, &ticket.key, closing(reason, Some("canceled")));

        assert_eq!(refused, Err(TicketError::Missing { field: "reason" }));
    }
    assert_eq!(changes(&opened), before);
    assert_eq!(text(&opened, &ticket.id, "status").as_deref(), Some("open"));
}

#[test]
fn done_needs_a_work_link() {
    let repo = Repo::new("ticket-close-work");
    let opened = repo.opened();
    let ticket = create(&opened, new("feature", "Unlinked"));
    let before = changes(&opened);

    for resolution in [None, Some("done")] {
        let refused = close(&opened, &ticket.key, closing("Shipped", resolution));

        assert_eq!(
            refused,
            Err(TicketError::CloseNeedsWork {
                key: ticket.key.clone()
            })
        );
    }
    assert_eq!(changes(&opened), before);
}

#[test]
fn any_kind_of_work_link_lets_a_ticket_close_as_done() {
    let repo = Repo::new("ticket-close-kinds");
    let opened = repo.opened();
    let branch = tickets::NewWork {
        branch: Some("zy.1-work".to_owned()),
        ..tickets::NewWork::default()
    };
    let artifact = tickets::NewWork {
        artifact: Some("https://example.com/post".to_owned()),
        ..tickets::NewWork::default()
    };

    for work in [branch, artifact] {
        let ticket = create(&opened, new("feature", "Linked"));
        link(&opened, &ticket.key, work);

        let closed = close(&opened, &ticket.key, closing("Shipped", None)).unwrap();

        assert_eq!(closed.resolution.as_deref(), Some("done"));
    }
}

#[test]
fn canceled_needs_neither_work_nor_a_replacement() {
    let repo = Repo::new("ticket-close-canceled");
    let opened = repo.opened();
    let ticket = create(&opened, new("feature", "Dropped"));

    let closed = close(
        &opened,
        &ticket.key,
        closing("Not needed", Some("canceled")),
    )
    .unwrap();

    assert_eq!(closed.status, "closed");
    assert_eq!(closed.resolution.as_deref(), Some("canceled"));
    assert_eq!(closed.replaced_by, None);
    assert_eq!(closed.derived.done, Some(false));
}

#[test]
fn replaced_needs_the_ticket_that_carries_the_work_on() {
    let repo = Repo::new("ticket-close-replaced");
    let opened = repo.opened();
    let ticket = create(&opened, new("feature", "Duplicate"));
    let other = create(&opened, new("feature", "The original"));
    let before = changes(&opened);

    let refused = close(&opened, &ticket.key, closing("Duplicate", Some("replaced")));

    assert_eq!(
        refused,
        Err(TicketError::CloseNeedsReplacement {
            key: ticket.key.clone()
        })
    );
    assert_eq!(changes(&opened), before);

    let closed = close(
        &opened,
        &ticket.key,
        TicketClose {
            replaced_by: Some(other.key.clone()),
            ..closing("Duplicate of the original", Some("replaced"))
        },
    )
    .unwrap();

    assert_eq!(closed.resolution.as_deref(), Some("replaced"));
    assert_eq!(closed.replaced_by.as_deref(), Some(other.key.as_str()));
    let stored = stored(&opened, &ticket.id);
    assert_eq!(
        stored.get::<ObjectId>("replacedBy").unwrap(),
        other.id.parse().ok()
    );
}

#[test]
fn a_replacement_must_be_another_ticket_of_the_space() {
    let repo = Repo::new("ticket-close-replacement");
    let opened = repo.opened();
    let ticket = create(&opened, new("feature", "Duplicate"));
    let replaced_by = |key: &str| TicketClose {
        replaced_by: Some(key.to_owned()),
        ..closing("Duplicate", Some("replaced"))
    };
    let before = changes(&opened);

    assert_eq!(
        close(&opened, &ticket.key, replaced_by(&ticket.key)),
        Err(TicketError::ReplacedByItself {
            key: ticket.key.clone()
        })
    );
    assert!(matches!(
        close(&opened, &ticket.key, replaced_by("zy.99")),
        Err(TicketError::Key(KeyError::KeyNotFound { .. }))
    ));
    assert_eq!(changes(&opened), before);
}

#[test]
fn a_replacement_belongs_only_to_replaced() {
    let repo = Repo::new("ticket-close-replacement-only");
    let opened = repo.opened();
    let ticket = linked(&opened, "Shipped");
    let other = create(&opened, new("feature", "Other"));

    for resolution in [None, Some("done"), Some("canceled")] {
        let refused = close(
            &opened,
            &ticket.key,
            TicketClose {
                replaced_by: Some(other.key.clone()),
                ..closing("Shipped", resolution)
            },
        );

        assert_eq!(refused, Err(TicketError::ReplacementWithoutReplaced));
    }
}

#[test]
fn a_resolution_is_one_of_three() {
    let repo = Repo::new("ticket-close-resolution");
    let opened = repo.opened();
    let ticket = linked(&opened, "Shipped");

    let refused = close(&opened, &ticket.key, closing("Shipped", Some("duplicate")));

    assert_eq!(
        refused,
        Err(TicketError::NotAResolution {
            text: "duplicate".to_owned()
        })
    );
}

#[test]
fn a_closed_ticket_is_not_closed_again() {
    let repo = Repo::new("ticket-close-twice");
    let opened = repo.opened();
    let ticket = linked(&opened, "Shipped");
    close(&opened, &ticket.key, closing("Shipped", None)).unwrap();
    let before = changes(&opened);

    let refused = close(&opened, &ticket.key, closing("Again", Some("canceled")));

    assert_eq!(
        refused,
        Err(TicketError::AlreadyClosed {
            key: ticket.key.clone()
        })
    );
    assert_eq!(changes(&opened), before);
    assert_eq!(
        text(&opened, &ticket.id, "closingComment").as_deref(),
        Some("Shipped")
    );
}
