//! Changing a ticket (RFC 0002, "The ticket", "Commands, JSON and the seam"): `update` writes the
//! fields `--set` names and the edges and labels the relation flags add and remove, all in one
//! change, with `updatedAt` and `updatedBy` beside them. A field `nxs` writes itself, such as
//! `key`, `createdBy` or `v1Id`, is refused, and so is an edge to a key the space does not hold.
//! A refusal writes nothing.

use nocentraldb::{ObjectId, Value};

use super::create::{create, new, stored};
use crate::members::tests::{block_on, Repo, DEVICE_TAG};
use crate::opened::Opened;
use crate::tickets::keys::KeyError;
use crate::tickets::{self, Ticket, TicketError, TicketUpdate};

/// The changes this member made that no relay has confirmed: every change it wrote, offline.
fn changes(opened: &Opened) -> u64 {
    opened.db().sync().current().unconfirmed
}

fn update(opened: &Opened, key: &str, update: TicketUpdate) -> Result<Ticket, TicketError> {
    block_on(tickets::update(opened, key, update))
}

fn set(pairs: &[(&str, &str)]) -> TicketUpdate {
    TicketUpdate {
        set: pairs
            .iter()
            .map(|(f, v)| ((*f).to_owned(), (*v).to_owned()))
            .collect(),
        ..TicketUpdate::default()
    }
}

fn links(opened: &Opened, id: &str, field: &str) -> Vec<ObjectId> {
    stored(opened, id)
        .get::<&[Value]>(field)
        .unwrap()
        .unwrap_or_default()
        .iter()
        .map(|v| ObjectId::try_from(v).unwrap())
        .collect()
}

fn owned(keys: &[&str]) -> Vec<String> {
    keys.iter().map(|k| (*k).to_owned()).collect()
}

#[test]
fn several_flags_in_one_call_are_one_change() {
    let repo = Repo::new("ticket-update-one-change");
    let opened = repo.opened();
    let epic = create(&opened, new("epic", "The epic"));
    let other = create(&opened, new("chore", "Another"));
    let ticket = create(&opened, new("feature", "A ticket"));
    let before = changes(&opened);

    let updated = update(
        &opened,
        &ticket.key,
        TicketUpdate {
            add_dep: owned(&[&other.key]),
            add_contributes: owned(&[&epic.key]),
            add_mention: owned(&[&other.key]),
            add_label: owned(&["rfc"]),
            ..set(&[
                ("title", "A new title"),
                ("priority", "P1"),
                ("parent", &epic.key),
                ("due", "2026-12-24"),
            ])
        },
    )
    .unwrap();

    assert_eq!(changes(&opened), before + 1, "one change");
    assert_eq!(updated.title, "A new title");
    assert_eq!(updated.priority, Some(1));
    assert_eq!(updated.parent.as_deref(), Some(epic.key.as_str()));
    assert_eq!(updated.due.as_deref(), Some("2026-12-24"));
    assert_eq!(updated.labels, ["rfc"]);
    assert_eq!(updated.deps.len(), 1);
    assert_eq!(updated.deps[0].key, other.key);
    assert_eq!(updated.contributes_to, std::slice::from_ref(&epic.key));
    assert_eq!(updated.mentions, std::slice::from_ref(&other.key));
    assert_eq!(
        links(&opened, &ticket.id, "dependsOn"),
        [other.id.parse().unwrap()]
    );
    assert_eq!(
        updated,
        block_on(tickets::show(&opened, &ticket.key)).unwrap()
    );
}

#[test]
fn an_update_writes_updated_by_and_updated_at_and_keeps_the_creation() {
    let repo = Repo::new("ticket-update-author");
    let opened = repo.opened();
    let me = repo.list().remove(0).member;
    let ticket = create(&opened, new("feature", "A ticket"));

    let updated = update(&opened, &ticket.key, set(&[("design", "The path")])).unwrap();

    let object = stored(&opened, &ticket.id);
    let text = |f| object.get::<&str>(f).unwrap().map(str::to_owned);
    assert_eq!(text("updatedBy"), Some(me.clone()));
    assert_eq!(text("createdBy"), Some(me));
    assert!(text("updatedAt").is_some());
    assert_eq!(updated.created_at, ticket.created_at);
    assert_eq!(updated.design, "The path");
    assert_eq!(updated.key, ticket.key);
}

#[test]
fn the_relation_flags_remove_what_they_added() {
    let repo = Repo::new("ticket-update-remove");
    let opened = repo.opened();
    let a = create(&opened, new("chore", "A"));
    let b = create(&opened, new("chore", "B"));
    let ticket = create(&opened, new("feature", "A ticket"));
    update(
        &opened,
        &ticket.key,
        TicketUpdate {
            add_dep: owned(&[&a.key, &b.key]),
            add_contributes: owned(&[&a.key]),
            add_mention: owned(&[&b.key]),
            add_label: owned(&["rfc", "cli"]),
            ..TicketUpdate::default()
        },
    )
    .unwrap();

    let updated = update(
        &opened,
        &ticket.key,
        TicketUpdate {
            remove_dep: owned(&[&a.key]),
            remove_contributes: owned(&[&a.key]),
            remove_mention: owned(&[&b.key]),
            remove_label: owned(&["rfc"]),
            ..TicketUpdate::default()
        },
    )
    .unwrap();

    assert_eq!(
        updated
            .deps
            .iter()
            .map(|e| e.key.clone())
            .collect::<Vec<_>>(),
        [b.key]
    );
    assert!(updated.contributes_to.is_empty());
    assert!(updated.mentions.is_empty());
    assert_eq!(updated.labels, ["cli"]);
}

#[test]
fn an_empty_value_clears_an_optional_field() {
    let repo = Repo::new("ticket-update-clear");
    let opened = repo.opened();
    let epic = create(&opened, new("epic", "The epic"));
    let ticket = create(
        &opened,
        tickets::NewTicket {
            parent: Some(epic.key.clone()),
            priority: Some("P2".to_owned()),
            due: Some("2026-12-01".to_owned()),
            design: Some("The path".to_owned()),
            ..new("feature", "A ticket")
        },
    );

    let updated = update(
        &opened,
        &ticket.key,
        set(&[
            ("parent", ""),
            ("priority", ""),
            ("due", ""),
            ("design", ""),
        ]),
    )
    .unwrap();

    assert_eq!(updated.parent, None);
    assert_eq!(updated.priority, None);
    assert_eq!(updated.due, None);
    assert_eq!(updated.design, "");
    assert!(block_on(tickets::show(&opened, &epic.key))
        .unwrap()
        .children
        .is_empty());
}

#[test]
fn a_field_nxs_writes_itself_is_refused_and_nothing_is_written() {
    let repo = Repo::new("ticket-update-protected");
    let opened = repo.opened();
    let ticket = create(&opened, new("feature", "A ticket"));
    let before = changes(&opened);

    for field in [
        "key",
        "createdBy",
        "created_by",
        "v1Id",
        "v1_id",
        "createdAt",
        "updatedBy",
    ] {
        let err = update(
            &opened,
            &ticket.key,
            set(&[("title", "Changed"), (field, "x.1")]),
        )
        .unwrap_err();
        assert!(
            matches!(&err, TicketError::NotSettable { field: f, .. } if f == field),
            "{field}: {err:?}"
        );
    }

    assert_eq!(changes(&opened), before, "nothing was written");
    assert_eq!(
        block_on(tickets::show(&opened, &ticket.key)).unwrap().title,
        "A ticket"
    );
}

#[test]
fn a_field_that_is_not_settable_is_refused() {
    let repo = Repo::new("ticket-update-unknown-field");
    let opened = repo.opened();
    let ticket = create(&opened, new("feature", "A ticket"));

    for field in ["status", "resolution", "labels", "deps", "colour"] {
        let err = update(&opened, &ticket.key, set(&[(field, "x")])).unwrap_err();
        assert!(
            matches!(&err, TicketError::NotSettable { field: f, .. } if f == field),
            "{field}: {err:?}"
        );
    }
}

#[test]
fn an_edge_to_an_unknown_key_is_key_not_found_and_nothing_is_written() {
    let repo = Repo::new("ticket-update-unknown-edge");
    let opened = repo.opened();
    let ticket = create(&opened, new("feature", "A ticket"));
    let unknown = format!("{DEVICE_TAG}.99");
    let before = changes(&opened);

    let flags = [
        TicketUpdate {
            add_dep: owned(&[&unknown]),
            ..set(&[("title", "Changed")])
        },
        TicketUpdate {
            add_contributes: owned(&[&unknown]),
            ..set(&[("title", "Changed")])
        },
        TicketUpdate {
            add_mention: owned(&[&unknown]),
            ..set(&[("title", "Changed")])
        },
        set(&[("title", "Changed"), ("parent", &unknown)]),
    ];
    for flag in flags {
        let err = update(&opened, &ticket.key, flag).unwrap_err();
        assert!(
            matches!(err, TicketError::Key(KeyError::KeyNotFound { .. })),
            "{err:?}"
        );
    }
    let err = update(&opened, &unknown, set(&[("title", "Changed")])).unwrap_err();
    assert!(matches!(
        err,
        TicketError::Key(KeyError::KeyNotFound { .. })
    ));

    assert_eq!(changes(&opened), before, "nothing was written");
    assert_eq!(
        block_on(tickets::show(&opened, &ticket.key)).unwrap().title,
        "A ticket"
    );
}

#[test]
fn a_value_is_checked_as_create_checks_it() {
    let repo = Repo::new("ticket-update-checks");
    let opened = repo.opened();
    let ticket = create(&opened, new("feature", "A ticket"));
    let before = changes(&opened);

    let refused = [
        set(&[("title", "")]),
        set(&[("title", "Two\nlines")]),
        set(&[("description", " ")]),
        set(&[("type", "story")]),
        set(&[("type", "")]),
        set(&[("priority", "p2")]),
        set(&[("due", "tomorrow")]),
        set(&[("assignee", "carsten")]),
        set(&[("title", "One"), ("title", "Two")]),
        TicketUpdate {
            add_label: owned(&[" "]),
            ..TicketUpdate::default()
        },
        TicketUpdate {
            add_label: owned(&["rfc"]),
            remove_label: owned(&["rfc"]),
            ..TicketUpdate::default()
        },
        TicketUpdate {
            add_dep: owned(&[&ticket.key]),
            ..TicketUpdate::default()
        },
        TicketUpdate::default(),
    ];
    for flags in refused {
        assert!(
            update(&opened, &ticket.key, flags.clone()).is_err(),
            "{flags:?}"
        );
    }
    assert_eq!(changes(&opened), before, "nothing was written");
}

#[test]
fn the_aliases_of_create_set_their_fields() {
    let repo = Repo::new("ticket-update-aliases");
    let opened = repo.opened();
    let ticket = create(&opened, new("feature", "A ticket"));

    let updated = update(
        &opened,
        &ticket.key,
        set(&[
            ("defer", "2026-12-02"),
            ("dod", "It holds"),
            ("completion_criterion", "It holds"),
        ]),
    );
    assert!(updated.is_err(), "one field set twice under two names");

    let updated = update(
        &opened,
        &ticket.key,
        set(&[("defer", "2026-12-02"), ("dod", "It holds")]),
    )
    .unwrap();
    assert_eq!(updated.defer_until.as_deref(), Some("2026-12-02"));
    assert_eq!(updated.completion_criterion, "It holds");
}

#[test]
fn a_type_and_a_parent_keep_two_levels() {
    let repo = Repo::new("ticket-update-levels");
    let opened = repo.opened();
    let epic = create(&opened, new("epic", "The epic"));
    let feature = create(&opened, new("feature", "A feature"));
    let child = create(
        &opened,
        tickets::NewTicket {
            parent: Some(epic.key.clone()),
            ..new("bug", "A child")
        },
    );

    let under_feature = update(&opened, &child.key, set(&[("parent", &feature.key)]));
    let epic_with_parent = update(&opened, &child.key, set(&[("type", "epic")]));
    let epic_under_epic = update(&opened, &epic.key, set(&[("parent", &epic.key)]));
    let epic_with_children = update(&opened, &epic.key, set(&[("type", "chore")]));

    assert!(matches!(
        under_feature,
        Err(TicketError::ParentNotEpic { .. })
    ));
    assert!(matches!(epic_with_parent, Err(TicketError::EpicWithParent)));
    assert!(matches!(epic_under_epic, Err(TicketError::EpicWithParent)));
    assert!(matches!(
        epic_with_children,
        Err(TicketError::EpicWithChildren { .. })
    ));

    let moved = update(
        &opened,
        &child.key,
        set(&[("type", "epic"), ("parent", "")]),
    )
    .unwrap();
    assert_eq!(moved.kind, "epic");
    assert_eq!(moved.parent, None);
}
