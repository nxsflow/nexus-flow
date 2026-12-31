//! NXS-148: focus, and the goal position in the `next` order (RFC 0005, "Ranking", "What v1's
//! priority becomes"). A ticket's `focus` is `direct` when it serves a goal in focus, `inherited`
//! when its epic is `direct` or `inherited`, or when it is an unresolved dependency of a ticket
//! that is, `none` otherwise, and `null` for a reader without a copy of the coordination space.
//! A ticket ranks by the first goal in the order among those it serves or inherits, and `next`
//! orders by that goal's position after the status and before the priority. Focus never changes
//! readiness. `list --focus` lists the tickets in focus in the order of their goals, and
//! `list --goal` the tickets that serve one goal.

mod common;

use common::block_on;
use common::checkout::Checkout;
use nexus_flow_store::goals::{self, Goal, GoalError, GoalPlace, NewGoal};
use nexus_flow_store::id::SpaceId;
use nexus_flow_store::opened::Opened;
use nexus_flow_store::requests;
use nexus_flow_store::tickets::{
    self, Focus, FocusGoal, NewReference, NewTicket, Ticket, TicketError, TicketQuery,
};
use nocentraldb::{ObjectId, Reference as Target, Value};

/// The `now` the tests read the lanes at.
const NOW: &str = "2026-12-01T00:00:00Z";

/// A repository space whose device created a coordination space.
fn coordinated(test: &str) -> Checkout {
    coordinated_in(test).0
}

/// A repository space whose device created a coordination space, and that space's id.
fn coordinated_in(test: &str) -> (Checkout, SpaceId) {
    let checkout = Checkout::new(test);
    let space = block_on(requests::create(&mut checkout.opened(), Some("app")))
        .unwrap()
        .coordination;
    (checkout, space)
}

/// Adds a goal titled `title`, in focus and last in the order when `focus`, `later` otherwise.
fn goal(opened: &Opened, title: &str, focus: bool) -> Goal {
    block_on(goals::add(
        opened,
        NewGoal {
            coordination: true,
            consumer: Some("app".to_owned()),
            title: title.to_owned(),
            focus: focus.then_some(GoalPlace::Last),
            ..NewGoal::default()
        },
    ))
    .unwrap()
}

/// A ticket of `kind` titled `title`, with what `more` sets besides.
fn make(opened: &Opened, kind: &str, title: &str, more: impl FnOnce(&mut NewTicket)) -> Ticket {
    let mut new = NewTicket {
        kind: kind.to_owned(),
        title: title.to_owned(),
        description: "Why it exists".to_owned(),
        ..NewTicket::default()
    };
    more(&mut new);
    block_on(tickets::create(opened, new)).unwrap()
}

/// A ticket of `kind` titled `title` at the priority `p`.
fn at(opened: &Opened, kind: &str, title: &str, p: &str) -> Ticket {
    make(opened, kind, title, |t| t.priority = Some(p.to_owned()))
}

/// Writes that the ticket `key` serves `goal`.
fn serve(opened: &Opened, key: &str, goal: &Goal) {
    block_on(tickets::reference(
        opened,
        key,
        NewReference {
            kind: "serves".to_owned(),
            target: goal.key.clone(),
            ..NewReference::default()
        },
    ))
    .unwrap();
}

/// What `query` lists, in the order listed.
fn listed(opened: &Opened, query: TicketQuery) -> Vec<Ticket> {
    block_on(tickets::list(opened, query)).unwrap().items
}

/// The lane `next` at [`NOW`].
fn next(opened: &Opened) -> Vec<Ticket> {
    listed(
        opened,
        TicketQuery {
            lane: Some("next".to_owned()),
            now: Some(NOW.to_owned()),
            ..TicketQuery::default()
        },
    )
}

fn keys(tickets: &[Ticket]) -> Vec<String> {
    tickets.iter().map(|t| t.key.clone()).collect()
}

fn of(tickets: &[&Ticket]) -> Vec<String> {
    tickets.iter().map(|t| t.key.clone()).collect()
}

/// The listed ticket `key` among `tickets`.
fn find<'a>(tickets: &'a [Ticket], key: &str) -> &'a Ticket {
    tickets.iter().find(|t| t.key == key).unwrap()
}

/// `goal` as a ticket's `focus_goal` names it, at `position`.
fn focus_goal(goal: &Goal, position: i64) -> Option<FocusGoal> {
    Some(FocusGoal {
        id: goal.id.clone(),
        key: goal.key.clone(),
        title: goal.title.clone(),
        position,
    })
}

fn focus(ticket: &Ticket) -> Option<&str> {
    ticket.derived.focus.map(Focus::as_str)
}

#[test]
fn the_worked_example_an_inherited_dependency_ranks_before_a_p1_ticket_that_serves_no_goal() {
    let checkout = coordinated("focus-worked-example");
    let opened = checkout.opened();
    let customers = goal(&opened, "Win 20 paying customers", true);
    let migration = at(&opened, "chore", "Database migration", "P3");
    let refactoring = at(&opened, "chore", "Refactoring", "P1");
    let webhook = make(&opened, "feature", "Webhook", |t| {
        t.priority = Some("P2".to_owned());
        t.depends_on = vec![migration.key.clone()];
    });
    serve(&opened, &webhook.key, &customers);

    let next = next(&opened);

    assert_eq!(keys(&next), of(&[&migration, &refactoring]));
    assert_eq!(focus(&next[0]), Some("inherited"));
    assert_eq!(next[0].derived.focus_goal, focus_goal(&customers, 1));
    assert_eq!(focus(&next[1]), Some("none"));
    assert_eq!(next[1].derived.focus_goal, None);
    let shown = checkout.show(&opened, &webhook.key);
    assert_eq!(focus(&shown), Some("direct"));
    assert_eq!(shown.derived.focus_goal, focus_goal(&customers, 1));
}

#[test]
fn a_ticket_ranks_by_the_first_goal_in_the_order_among_those_it_serves_or_inherits() {
    let checkout = coordinated("focus-first-goal");
    let opened = checkout.opened();
    let first = goal(&opened, "First", true);
    let second = goal(&opened, "Second", true);
    let later = goal(&opened, "Later", false);
    // Serves the second goal, and stands in the way of the first goal's ticket.
    let both = at(&opened, "feature", "Both", "P4");
    let lead = make(&opened, "feature", "Lead", |t| {
        t.priority = Some("P4".to_owned());
        t.depends_on = vec![both.key.clone()];
    });
    serve(&opened, &lead.key, &first);
    serve(&opened, &both.key, &second);
    // An epic that serves the second goal, and its child.
    let epic = at(&opened, "epic", "Second's epic", "P4");
    serve(&opened, &epic.key, &second);
    let child = make(&opened, "feature", "Second's child", |t| {
        t.priority = Some("P0".to_owned());
        t.parent = Some(epic.key.clone());
    });
    let urgent = at(&opened, "bug", "Urgent, no goal", "P0");
    let shelved = at(&opened, "bug", "Serves a goal not in focus", "P0");
    serve(&opened, &shelved.key, &later);

    let next = next(&opened);

    let both = find(&next, &both.key);
    assert_eq!(focus(both), Some("direct"));
    assert_eq!(both.derived.focus_goal, focus_goal(&first, 1));
    let child = find(&next, &child.key);
    assert_eq!(focus(child), Some("inherited"));
    assert_eq!(child.derived.focus_goal, focus_goal(&second, 2));
    let shelved = find(&next, &shelved.key);
    assert_eq!(focus(shelved), Some("none"));
    assert_eq!(shelved.derived.focus_goal, None);
    assert_eq!(
        keys(&next),
        of(&[both, child, &epic, &urgent, shelved]),
        "goal 1's work, then goal 2's, then the rest, each by priority"
    );
}

#[test]
fn a_resolved_dependency_inherits_nothing() {
    let checkout = coordinated("focus-resolved-dependency");
    let opened = checkout.opened();
    let customers = goal(&opened, "Win 20 paying customers", true);
    let dropped = checkout.ticket(&opened, "Dropped dependency");
    let lead = checkout.dependent(&opened, "Lead", &[&dropped]);
    serve(&opened, &lead.key, &customers);
    checkout.close(&opened, &dropped.id, "canceled");

    let shown = checkout.show(&opened, &dropped.key);

    assert_eq!(focus(&shown), Some("none"));
}

#[test]
fn a_reader_without_the_coordination_space_gets_focus_null_and_next_orders_without_it() {
    let (elsewhere, coordination) = coordinated_in("focus-null-elsewhere");
    let far = goal(&elsewhere.opened(), "Far goal", true);
    let checkout = Checkout::new("focus-null-reader");
    let opened = checkout.opened();
    let served = at(&opened, "feature", "Serves the far goal", "P3");
    let urgent = at(&opened, "feature", "Urgent", "P1");
    write_serves(&checkout, &opened, &served.id, coordination, &far.id);

    let next = next(&opened);

    assert_eq!(keys(&next), of(&[&urgent, &served]), "priority alone ranks");
    for ticket in &next {
        assert_eq!(focus(ticket), None);
        assert_eq!(ticket.derived.focus_goal, None);
    }
    assert_eq!(focus(&checkout.show(&opened, &served.key)), None);
}

#[test]
fn readiness_is_unchanged_by_focus() {
    let checkout = coordinated("focus-readiness");
    let opened = checkout.opened();
    let customers = goal(&opened, "Win 20 paying customers", true);
    let blocker = checkout.ticket(&opened, "Blocker");
    let blocked = checkout.dependent(&opened, "Blocked", &[&blocker]);
    let deferred = make(&opened, "feature", "Deferred", |t| {
        t.defer_until = Some("2099-01-01".to_owned())
    });
    let before: Vec<_> = [&blocker, &blocked, &deferred]
        .iter()
        .map(|t| checkout.show(&opened, &t.key).derived)
        .collect();

    serve(&opened, &blocked.key, &customers);
    serve(&opened, &deferred.key, &customers);

    for (ticket, was) in [&blocker, &blocked, &deferred].iter().zip(before) {
        let now = checkout.show(&opened, &ticket.key).derived;
        assert_ne!(now.focus, None, "{} has a focus", ticket.key);
        assert_eq!(
            (now.ready, now.blocked, now.deferred),
            (was.ready, was.blocked, was.deferred),
            "{}",
            ticket.key
        );
    }
    assert_eq!(keys(&next(&opened)), of(&[&blocker]));
}

#[test]
fn list_focus_lists_the_tickets_in_focus_in_the_order_of_their_goals() {
    let checkout = coordinated("focus-list-focus");
    let opened = checkout.opened();
    let first = goal(&opened, "First", true);
    let second = goal(&opened, "Second", true);
    let for_second = checkout.ticket(&opened, "For the second goal");
    serve(&opened, &for_second.key, &second);
    checkout.ticket(&opened, "For no goal");
    let dependency = checkout.ticket(&opened, "Dependency of the first goal's ticket");
    let for_first = checkout.dependent(&opened, "For the first goal", &[&dependency]);
    serve(&opened, &for_first.key, &first);

    let focused = listed(
        &opened,
        TicketQuery {
            focus: true,
            ..TicketQuery::default()
        },
    );

    assert_eq!(keys(&focused), of(&[&dependency, &for_first, &for_second]));
}

#[test]
fn list_goal_lists_the_tickets_that_serve_that_goal() {
    let checkout = coordinated("focus-list-goal");
    let opened = checkout.opened();
    let first = goal(&opened, "First", true);
    let later = goal(&opened, "Later", false);
    let dependency = checkout.ticket(&opened, "Dependency");
    let direct = checkout.dependent(&opened, "Serves the first goal", &[&dependency]);
    serve(&opened, &direct.key, &first);
    let shelved = checkout.ticket(&opened, "Serves the later goal");
    serve(&opened, &shelved.key, &later);

    let goal = |goal: &Goal| {
        keys(&listed(
            &opened,
            TicketQuery {
                goal: Some(goal.key.clone()),
                ..TicketQuery::default()
            },
        ))
    };

    assert_eq!(goal(&first), of(&[&direct]));
    assert_eq!(goal(&later), of(&[&shelved]));
}

#[test]
fn list_goal_refuses_a_goal_the_coordination_space_does_not_hold() {
    let checkout = coordinated("focus-list-goal-unknown");
    let opened = checkout.opened();

    let refused = block_on(tickets::list(
        &opened,
        TicketQuery {
            goal: Some("qq.9".to_owned()),
            ..TicketQuery::default()
        },
    ));

    assert!(
        matches!(
            refused,
            Err(TicketError::Goal(GoalError::GoalNotFound { .. }))
        ),
        "{refused:?}"
    );
}

#[test]
fn list_focus_without_a_coordination_space_is_refused() {
    let checkout = Checkout::new("focus-list-focus-alone");
    let opened = checkout.opened();

    let refused = block_on(tickets::list(
        &opened,
        TicketQuery {
            focus: true,
            ..TicketQuery::default()
        },
    ));

    assert_eq!(
        refused.map(|page| page.items),
        Err(TicketError::Goal(GoalError::NoCoordinationSpace))
    );
}

/// Writes a `serves` reference of the ticket `id` to the goal `goal` of the coordination space
/// `space`, as another client would, with no check.
fn write_serves(checkout: &Checkout, opened: &Opened, id: &str, space: SpaceId, goal: &str) {
    let ticket: ObjectId = id.parse().unwrap();
    let goal: ObjectId = goal.parse().unwrap();
    block_on(opened.write(&checkout.space, |w| {
        w.create(
            "ticketsReference",
            [
                ("ticket", Value::from(ticket)),
                ("kind", Value::from("serves")),
                (
                    "target",
                    Value::from(Target::new(space.to_string().parse().unwrap(), goal)),
                ),
                ("label", Value::from("far goal")),
                ("createdAt", Value::from("2026-11-30T00:00:00.000000Z")),
            ],
        )
        .map(drop)
    }))
    .unwrap();
}

#[test]
fn a_filtered_list_keeps_the_focus_a_ticket_inherits_from_one_it_leaves_out() {
    let checkout = coordinated("focus-filtered-list");
    let opened = checkout.opened();
    let customers = goal(&opened, "Win 20 paying customers", true);
    let migration = at(&opened, "chore", "Database migration", "P3");
    let webhook = make(&opened, "feature", "Webhook", |t| {
        t.depends_on = vec![migration.key.clone()];
    });
    serve(&opened, &webhook.key, &customers);

    let chores = listed(
        &opened,
        TicketQuery {
            status: Some("open".to_owned()),
            types: vec!["chore".to_owned()],
            ..TicketQuery::default()
        },
    );

    assert_eq!(keys(&chores), of(&[&migration]));
    assert_eq!(focus(&chores[0]), Some("inherited"));
    assert_eq!(chores[0].derived.focus_goal, focus_goal(&customers, 1));
}
