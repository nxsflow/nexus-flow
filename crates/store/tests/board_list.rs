//! NXS-651: the board's order and its filters (RFC 0014, "The order", "Commands", "The browser
//! package"): the goal's place, then the ticket's priority, then the entry's own priority, then
//! the age; `--mine`, `--all` and a repository's entries; and the open entries that name one
//! ticket, for a ticket card.

mod common;

use std::fs;

use common::checkout::Checkout;
use common::{block_on, keys};
use nexus_flow_store::board::{self, BoardFilter, BoardPost, GoalChoice};
use nexus_flow_store::goals::{self, Goal, GoalPlace, NewGoal};
use nexus_flow_store::opened::{self, Opened};
use nexus_flow_store::requests::{self, Repository};
use nexus_flow_store::space::init;

fn coordinated(test: &str) -> Checkout {
    let checkout = Checkout::new(test);
    block_on(requests::create(&mut checkout.opened(), Some("app"))).unwrap();
    checkout
}

fn own(opened: &Opened) -> Repository {
    block_on(requests::own_repository(opened)).unwrap()
}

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

/// Posts a ticket entry outside nexus-flow and returns its key.
fn post(
    opened: &Opened,
    summary: &str,
    goal: Option<&Goal>,
    ticket_priority: Option<i64>,
    priority: i64,
) -> String {
    block_on(board::post(
        opened,
        &own(opened),
        BoardPost {
            ticket: Some(format!("NXS-{summary}")),
            ticket_priority,
            summary: summary.to_owned(),
            priority,
            goal: goal.map_or(GoalChoice::NoGoal, |g| GoalChoice::Goal(g.key.clone())),
            ..BoardPost::default()
        },
    ))
    .unwrap()
    .entry
    .key
}

fn summaries(opened: &Opened, own: Option<&Repository>, filter: &BoardFilter) -> Vec<String> {
    block_on(board::list(opened, own, filter))
        .unwrap()
        .into_iter()
        .map(|e| e.summary)
        .collect()
}

#[test]
fn the_board_orders_by_goal_place_ticket_priority_entry_priority_and_age() {
    let checkout = coordinated("board-order");
    let opened = checkout.opened();
    let first = goal(&opened, "First", true);
    let second = goal(&opened, "Second", true);
    let later = goal(&opened, "Later", false);

    post(&opened, "no-goal", None, Some(0), 0);
    post(&opened, "later-goal", Some(&later), Some(0), 0);
    post(&opened, "second", Some(&second), Some(0), 0);
    post(&opened, "first-unset", Some(&first), None, 0);
    post(&opened, "first-p2-entry-p3", Some(&first), Some(2), 3);
    post(&opened, "first-p2-entry-p1", Some(&first), Some(2), 1);
    post(&opened, "first-p2-entry-p1-newer", Some(&first), Some(2), 1);

    assert_eq!(
        summaries(&opened, None, &BoardFilter::default()),
        [
            "first-p2-entry-p1",
            "first-p2-entry-p1-newer",
            "first-p2-entry-p3",
            "first-unset",
            "second",
            "no-goal",
            "later-goal",
        ],
        "a goal not in focus and no goal are one group, where the older entry goes first"
    );

    block_on(goals::edit(
        &opened,
        &second.key,
        goals::GoalEdit {
            place: Some(GoalPlace::First),
            ..goals::GoalEdit::default()
        },
    ))
    .unwrap();
    assert_eq!(
        summaries(&opened, None, &BoardFilter::default())[0],
        "second",
        "the goal's place is read from the goal, not the snapshot"
    );
}

#[test]
fn a_repositorys_entries_and_a_tickets_entries_are_listed_apart() {
    let checkout = Checkout::new("board-filters");
    let coordination = block_on(requests::create(&mut checkout.opened(), Some("app")))
        .unwrap()
        .coordination;
    let opened = checkout.opened();
    let infra_repo = checkout.base.join("infra");
    fs::create_dir_all(&infra_repo).unwrap();
    block_on(init(&infra_repo, &checkout.data, keys(&checkout.data))).unwrap();
    let mut infra = block_on(opened::repository(
        &infra_repo,
        &checkout.data,
        keys(&checkout.data),
    ))
    .unwrap();
    block_on(requests::join(&mut infra, coordination, Some("infra"))).unwrap();
    assert_ne!(own(&infra).space, own(&opened).space);

    let app_key = post(&opened, "651", None, None, 1);
    post(&infra, "700", None, None, 1);
    post(&opened, "652", None, None, 1);

    let app = BoardFilter {
        repository: Some("app".to_owned()),
        ..BoardFilter::default()
    };
    assert_eq!(summaries(&opened, None, &app), ["651", "652"]);
    let mine = BoardFilter {
        mine: true,
        ..BoardFilter::default()
    };
    assert_eq!(summaries(&infra, Some(&own(&infra)), &mine), ["700"]);
    assert_eq!(summaries(&opened, None, &BoardFilter::default()).len(), 3);

    let card = block_on(board::for_ticket(&opened, "app", "NXS-651")).unwrap();
    assert_eq!(
        card.iter().map(|e| e.key.as_str()).collect::<Vec<_>>(),
        [app_key.as_str()]
    );
    assert!(block_on(board::for_ticket(&opened, "infra", "NXS-651"))
        .unwrap()
        .is_empty());
}

#[test]
fn a_coordination_nexus_flow_toml_names_that_is_another_kind_of_space_is_named_so() {
    let checkout = Checkout::new("board-list-wrong-kind");
    let other = checkout.base.join("other");
    fs::create_dir_all(&other).unwrap();
    let report = block_on(init(&other, &checkout.data, keys(&checkout.data))).unwrap();
    let file = checkout.repo().join("nexus-flow.toml");
    let text = fs::read_to_string(&file).unwrap();
    let text = text.replacen(
        "\n[space]\n",
        &format!("\n[space]\ncoordination = \"{}\"\n", report.space),
        1,
    );
    fs::write(&file, text).unwrap();

    let refused = block_on(board::list(
        &checkout.opened(),
        None,
        &BoardFilter::default(),
    ))
    .expect_err("a repository space holds no board");
    let message = refused.to_string();
    assert!(
        message.contains(&report.space)
            && message.contains("repository space, not a coordination space"),
        "{message}"
    );
    assert!(
        !message.contains("names no coordination space"),
        "it names one, of the wrong kind: {message}"
    );
}
