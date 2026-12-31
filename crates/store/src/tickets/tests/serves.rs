//! A ticket serves a goal (RFC 0005, "A ticket serves a goal", "A member who reads one space but
//! not the other"): `reference` with the kind `serves` resolves a goal's key or object id in the
//! coordination space `nexus-flow.toml` names and writes the reference with the goal's key and
//! title as its label; a second `serves` to one goal is refused. A reference to a goal shows the
//! goal's status, `None` for a reader who cannot resolve it, and whether its space is the
//! current coordination space.

use nocentraldb::{Reference as Target, Value};

use super::create::{create, new};
use crate::goals::{self, GoalError, NewGoal};
use crate::members::tests::{block_on, Repo};
use crate::opened::Opened;
use crate::requests;
use crate::tickets::{self, GoalReference, NewReference, Reference, Ticket, TicketError};

/// The references' collection.
const REFERENCES: &str = "ticketsReference";

/// A `serves` reference to `goal`.
fn serves(goal: &str) -> NewReference {
    NewReference {
        kind: "serves".to_owned(),
        target: goal.to_owned(),
        ..NewReference::default()
    }
}

fn refer(opened: &Opened, key: &str, new: NewReference) -> Result<Ticket, TicketError> {
    block_on(tickets::reference(opened, key, new))
}

/// Gives `repo` a coordination space; returns its id.
fn coordinate(repo: &Repo) -> String {
    block_on(requests::create(&mut repo.opened(), Some("app")))
        .unwrap()
        .coordination
        .to_string()
}

/// Adds a goal titled `title` to the coordination space of `repo`.
fn goal(repo: &Repo, title: &str) -> goals::Goal {
    block_on(goals::add(
        &repo.opened(),
        NewGoal {
            coordination: true,
            consumer: Some("app".to_owned()),
            title: title.to_owned(),
            ..NewGoal::default()
        },
    ))
    .unwrap()
}

/// Writes a `serves` reference of the ticket `id` to `target` as another client would, with no
/// check.
fn write_serves(opened: &Opened, id: &str, target: Target, label: &str) {
    let (space, _) = &opened.spaces()[0];
    let id: nocentraldb::ObjectId = id.parse().unwrap();
    block_on(opened.write(space, |w| {
        w.create(
            REFERENCES,
            [
                ("ticket", Value::from(id)),
                ("kind", Value::from("serves")),
                ("target", Value::from(target)),
                ("label", Value::from(label)),
                ("createdAt", Value::from("2026-11-30T00:00:00.000000Z")),
            ],
        )
        .map(drop)
    }))
    .unwrap();
}

fn target(space: &str, id: &str) -> Target {
    let space: crate::id::SpaceId = space.parse().unwrap();
    Target::new(space.0, id.parse().unwrap())
}

#[test]
fn a_goal_named_by_its_key_is_served_with_its_key_and_title_as_label() {
    let repo = Repo::new("ticket-serves-key");
    let coordination = coordinate(&repo);
    let goal = goal(&repo, "Win 20 paying customers");
    let opened = repo.opened();
    let ticket = create(&opened, new("feature", "Checkout page"));

    let served = refer(&opened, &ticket.key, serves(&goal.key)).unwrap();

    assert_eq!(
        served.references,
        [Reference {
            kind: "serves".to_owned(),
            space: coordination,
            id: goal.id.clone(),
            label: Some(format!("{} Win 20 paying customers", goal.key)),
            state: "ok".to_owned(),
            goal: Some(GoalReference {
                status: Some("later".to_owned()),
                current: true,
            }),
        }]
    );
    assert_eq!(
        block_on(tickets::show(&opened, &ticket.key)).unwrap(),
        served
    );
}

#[test]
fn a_goal_named_by_its_object_id_is_served() {
    let repo = Repo::new("ticket-serves-id");
    coordinate(&repo);
    let goal = goal(&repo, "Ship v2");
    let opened = repo.opened();
    let ticket = create(&opened, new("feature", "Serving"));

    let served = refer(&opened, &ticket.key, serves(&goal.id)).unwrap();

    assert_eq!(served.references[0].id, goal.id);
}

#[test]
fn a_second_serves_to_one_goal_is_refused_and_writes_nothing() {
    let repo = Repo::new("ticket-serves-twice");
    coordinate(&repo);
    let goal = goal(&repo, "Ship v2");
    let opened = repo.opened();
    let ticket = create(&opened, new("feature", "Serving"));
    refer(&opened, &ticket.key, serves(&goal.key)).unwrap();

    let refused = refer(&opened, &ticket.key, serves(&goal.key));

    assert!(
        matches!(refused, Err(TicketError::GoalAlreadyServed { .. })),
        "{refused:?}"
    );
    let shown = block_on(tickets::show(&opened, &ticket.key)).unwrap();
    assert_eq!(shown.references.len(), 1);
}

#[test]
fn remove_deletes_the_serves_reference() {
    let repo = Repo::new("ticket-serves-remove");
    coordinate(&repo);
    let goal = goal(&repo, "Ship v2");
    let opened = repo.opened();
    let ticket = create(&opened, new("feature", "Serving"));
    refer(&opened, &ticket.key, serves(&goal.key)).unwrap();

    let removed = refer(
        &opened,
        &ticket.key,
        NewReference {
            remove: true,
            ..serves(&goal.key)
        },
    )
    .unwrap();

    assert_eq!(removed.references, []);
}

/// Without a coordination space a ticket serves a goal of its repository space (RFC 0013,
/// "Goals"), so a key that space does not hold is not found.
#[test]
fn serves_without_a_coordination_space_looks_in_the_repository_space() {
    let repo = Repo::new("ticket-serves-no-coordination");
    let opened = repo.opened();
    let ticket = create(&opened, new("feature", "Serving"));

    let refused = refer(&opened, &ticket.key, serves("cb.3"));

    assert_eq!(
        refused,
        Err(TicketError::Goal(GoalError::GoalNotFound {
            goal: "cb.3".to_owned()
        }))
    );
}

#[test]
fn a_goal_the_coordination_space_does_not_hold_is_not_found() {
    let repo = Repo::new("ticket-serves-unknown");
    coordinate(&repo);
    let opened = repo.opened();
    let ticket = create(&opened, new("feature", "Serving"));

    let refused = refer(&opened, &ticket.key, serves("qq.9"));

    assert!(
        matches!(
            refused,
            Err(TicketError::Goal(GoalError::GoalNotFound { .. }))
        ),
        "{refused:?}"
    );
}

#[test]
fn a_goal_in_another_coordination_space_is_not_current() {
    let repo = Repo::new("ticket-serves-other-coordination");
    let first = coordinate(&repo);
    let old = goal(&repo, "Old goal");
    let ticket = create(&repo.opened(), new("feature", "Serving"));
    refer(&repo.opened(), &ticket.key, serves(&old.key)).unwrap();
    block_on(requests::leave(&mut repo.opened())).unwrap();
    coordinate(&repo);
    let now = goal(&repo, "New goal");

    let served = refer(&repo.opened(), &ticket.key, serves(&now.key)).unwrap();

    let current = |space: &str| {
        served
            .references
            .iter()
            .find(|r| r.space == space)
            .and_then(|r| r.goal.as_ref())
            .map(|g| g.current)
    };
    assert_eq!(served.references.len(), 2);
    assert_eq!(current(&first), Some(false));
    assert_eq!(current(&served.references[1].space), Some(true));
}

#[test]
fn a_reader_without_the_coordination_space_sees_the_goal_not_accessible_with_its_label() {
    let elsewhere = Repo::new("ticket-serves-reader-elsewhere");
    let coordination = coordinate(&elsewhere);
    let far = goal(&elsewhere, "Far goal");
    let repo = Repo::new("ticket-serves-reader");
    let opened = repo.opened();
    let ticket = create(&opened, new("feature", "Serving"));
    let label = format!("{} Far goal", far.key);
    write_serves(&opened, &ticket.id, target(&coordination, &far.id), &label);

    let shown = block_on(tickets::show(&opened, &ticket.key)).unwrap();

    assert_eq!(
        shown.references,
        [Reference {
            kind: "serves".to_owned(),
            space: coordination,
            id: far.id.clone(),
            label: Some(label),
            state: "not_accessible".to_owned(),
            goal: Some(GoalReference {
                status: None,
                current: false,
            }),
        }]
    );
}

#[test]
fn two_serves_to_one_goal_written_concurrently_read_as_one() {
    let repo = Repo::new("ticket-serves-concurrent");
    let coordination = coordinate(&repo);
    let goal = goal(&repo, "Ship v2");
    let opened = repo.opened();
    let ticket = create(&opened, new("feature", "Serving"));
    for _ in 0..2 {
        write_serves(
            &opened,
            &ticket.id,
            target(&coordination, &goal.id),
            "label",
        );
    }

    let shown = block_on(tickets::show(&opened, &ticket.key)).unwrap();

    assert_eq!(shown.references.len(), 1);
}
