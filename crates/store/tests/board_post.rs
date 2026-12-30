//! NXS-651: posting an entry and reading it back (RFC 0014, "The entry", "Snapshots", "The ticket
//! link", "The order of delivery", step 1). A person's device posts here; what a pm may post and
//! change is `board_rule.rs`'s.

mod common;

use common::block_on;
use common::checkout::Checkout;
use nexus_flow_store::board::{
    self, BoardError, BoardPost, EntryKind, EntryState, GoalChoice, GoalSource, GoalSpace, Turn,
};
use nexus_flow_store::goals::{self, Goal, GoalPlace, NewGoal};
use nexus_flow_store::opened::Opened;
use nexus_flow_store::requests::{self, Repository};
use nexus_flow_store::tickets::{self, NewReference, NewTicket, Ticket};

/// A repository whose device created a coordination space, as `app`.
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

fn ticket(opened: &Opened, title: &str, priority: &str) -> Ticket {
    block_on(tickets::create(
        opened,
        NewTicket {
            kind: "feature".to_owned(),
            title: title.to_owned(),
            description: "Why".to_owned(),
            priority: Some(priority.to_owned()),
            ..NewTicket::default()
        },
    ))
    .unwrap()
}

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

/// A post of a ticket entry outside nexus-flow, with a goal.
fn linear(ticket: &str, goal: &Goal) -> BoardPost {
    BoardPost {
        ticket: Some(ticket.to_owned()),
        summary: "Answer the question on the merge rule".to_owned(),
        priority: 1,
        goal: GoalChoice::Goal(goal.key.clone()),
        ..BoardPost::default()
    }
}

#[test]
fn a_ticket_entry_outside_nexus_flow_is_posted_open_with_its_goal_snapshot() {
    let checkout = coordinated("board-post-linear");
    let opened = checkout.opened();
    let g2 = goal(&opened, "Agents coordinate", true);
    let post = BoardPost {
        ticket_priority: Some(2),
        ..linear("NXS-651", &g2)
    };

    let shown = block_on(board::post(&opened, &own(&opened), post)).unwrap();

    let entry = &shown.entry;
    assert!(
        entry.key.ends_with(".2"),
        "goals and entries share one numbering: {}",
        entry.key
    );
    assert_eq!(entry.kind, EntryKind::Ticket);
    assert_eq!(entry.repository.name, "app");
    assert_eq!(entry.pr, None);
    assert_eq!(entry.ticket.as_deref(), Some("NXS-651"));
    assert_eq!(entry.ticket_priority, Some(2));
    assert_eq!(entry.summary, "Answer the question on the merge rule");
    assert_eq!(entry.priority, 1);
    assert_eq!(entry.state, EntryState::Open);
    assert_eq!(entry.turn, Some(Turn::Owner));
    assert!(entry.shown);
    assert_eq!(entry.held, None);
    assert_eq!(
        (entry.head.as_deref(), entry.first_head.as_deref()),
        (None, None)
    );
    assert!(!entry.changed && !entry.code && !entry.expedite && !entry.conflict);
    assert_eq!(
        entry.waiting_since.as_deref(),
        Some(entry.created_at.as_str())
    );
    assert_eq!(entry.replies, 0);
    assert_eq!(entry.link, None, "the repository has no ticket link");
    let goal = entry.goal.as_ref().unwrap();
    assert_eq!(goal.key, g2.key);
    assert_eq!(goal.title, "Agents coordinate");
    assert_eq!(goal.position, Some(1));
    assert_eq!(goal.space, GoalSpace::Coordination);
    assert_eq!(goal.source, GoalSource::Ref);
    assert!(shown.thread.is_empty());

    let again = block_on(board::show(&opened, &entry.key)).unwrap();
    assert_eq!(again, shown);
    let by_id = block_on(board::show(&opened, &entry.id)).unwrap();
    assert_eq!(by_id, shown);
}

#[test]
fn a_ticket_outside_nexus_flow_needs_a_goal_or_no_goal() {
    let checkout = coordinated("board-post-goal-required");
    let opened = checkout.opened();
    let post = BoardPost {
        ticket: Some("NXS-651".to_owned()),
        summary: "Answer".to_owned(),
        ..BoardPost::default()
    };
    let refused = block_on(board::post(&opened, &own(&opened), post.clone())).unwrap_err();
    assert!(matches!(refused, BoardError::GoalRequired), "{refused:?}");
    assert_eq!(refused.code(), "goal_required");
    assert!(block_on(board::list(&opened, None, &Default::default()))
        .unwrap()
        .is_empty());

    let posted = block_on(board::post(
        &opened,
        &own(&opened),
        BoardPost {
            goal: GoalChoice::NoGoal,
            ..post
        },
    ))
    .unwrap();
    assert_eq!(posted.entry.goal, None);
}

#[test]
fn a_ticket_of_the_repository_is_copied_with_its_priority_and_the_goal_it_ranks_by() {
    let checkout = coordinated("board-post-ticket");
    let opened = checkout.opened();
    let later = goal(&opened, "Later", false);
    let first = goal(&opened, "First", true);
    let ticket = ticket(&opened, "The board", "P1");
    serve(&opened, &ticket.key, &first);

    let shown = block_on(board::post(
        &opened,
        &own(&opened),
        BoardPost {
            ticket: Some(ticket.key.clone()),
            summary: "Merge the board".to_owned(),
            priority: 2,
            ..BoardPost::default()
        },
    ))
    .unwrap();

    let entry = &shown.entry;
    assert_eq!(entry.ticket.as_deref(), Some(ticket.key.as_str()));
    assert_eq!(entry.ticket_priority, Some(1));
    assert_eq!(
        entry.goal.as_ref().map(|g| g.key.as_str()),
        Some(first.key.as_str())
    );
    assert_ne!(first.key, later.key);

    let explicit = block_on(board::post(
        &opened,
        &own(&opened),
        BoardPost {
            ticket: Some(ticket.key.clone()),
            summary: "Merge the board".to_owned(),
            goal: GoalChoice::Goal(later.key.clone()),
            ..BoardPost::default()
        },
    ))
    .unwrap();
    let goal = explicit.entry.goal.unwrap();
    assert_eq!(goal.key, later.key, "a goal pm gives wins");
    assert_eq!(goal.position, None, "not in focus");
}

#[test]
fn a_pr_entry_names_its_number_and_an_other_entry_its_url() {
    let checkout = coordinated("board-post-kinds");
    let opened = checkout.opened();
    let pr = block_on(board::post(
        &opened,
        &own(&opened),
        BoardPost {
            pr: Some(651),
            ticket: Some("NXS-651".to_owned()),
            summary: "Merge step 1".to_owned(),
            goal: GoalChoice::NoGoal,
            chat: Some("https://claude.ai/code/session_1".to_owned()),
            ..BoardPost::default()
        },
    ))
    .unwrap()
    .entry;
    assert_eq!(pr.kind, EntryKind::Pr);
    assert_eq!(pr.pr, Some(651));
    assert_eq!(pr.head, None, "step 1 takes no head");
    assert_eq!(pr.chat.as_deref(), Some("https://claude.ai/code/session_1"));

    let other = block_on(board::post(
        &opened,
        &own(&opened),
        BoardPost {
            url: Some("https://example.com/form".to_owned()),
            summary: "Sign the form".to_owned(),
            priority: 3,
            ..BoardPost::default()
        },
    ))
    .unwrap()
    .entry;
    assert_eq!(other.kind, EntryKind::Other);
    assert_eq!(other.url.as_deref(), Some("https://example.com/form"));
    assert_eq!(other.link, None, "a url is shown, not a link");
    assert_eq!(other.goal, None, "an other entry needs no goal");
}

#[test]
fn a_post_names_one_kind_one_line_and_a_priority_of_p0_to_p4() {
    let checkout = coordinated("board-post-checks");
    let opened = checkout.opened();
    let own = own(&opened);
    let base = BoardPost {
        url: Some("https://example.com".to_owned()),
        summary: "Sign".to_owned(),
        ..BoardPost::default()
    };
    for (post, code) in [
        (
            BoardPost {
                url: None,
                ..base.clone()
            },
            "kind_missing",
        ),
        (
            BoardPost {
                ticket: Some("NXS-1".to_owned()),
                goal: GoalChoice::NoGoal,
                ..base.clone()
            },
            "kind_ambiguous",
        ),
        (
            BoardPost {
                summary: " ".to_owned(),
                ..base.clone()
            },
            "missing",
        ),
        (
            BoardPost {
                summary: "two\nlines".to_owned(),
                ..base.clone()
            },
            "not_one_line",
        ),
        (
            BoardPost {
                priority: 5,
                ..base.clone()
            },
            "priority_invalid",
        ),
        (
            BoardPost {
                pr: Some(0),
                url: None,
                goal: GoalChoice::NoGoal,
                ..base.clone()
            },
            "pr_invalid",
        ),
        (
            BoardPost {
                goal: GoalChoice::Goal("zz.9".to_owned()),
                ..base.clone()
            },
            "goal_not_found",
        ),
    ] {
        let refused = block_on(board::post(&opened, &own, post)).unwrap_err();
        assert_eq!(refused.code(), code, "{refused}");
    }
    assert!(block_on(board::list(&opened, None, &Default::default()))
        .unwrap()
        .is_empty());
}

#[test]
fn a_ticket_link_makes_the_entrys_link_from_the_key() {
    let checkout = coordinated("board-post-ticket-link");
    let opened = checkout.opened();
    let own = own(&opened);
    let refused = block_on(board::set_ticket_link(
        &opened,
        &own,
        "http://linear.app/{ticket}",
    ))
    .unwrap_err();
    assert_eq!(refused.code(), "ticket_link_invalid");
    let refused = block_on(board::set_ticket_link(
        &opened,
        &own,
        "https://linear.app/x/issue/",
    ))
    .unwrap_err();
    assert_eq!(refused.code(), "ticket_link_invalid");

    let set = block_on(board::set_ticket_link(
        &opened,
        &own,
        "https://linear.app/acme/issue/{ticket}",
    ))
    .unwrap();
    assert_eq!(
        set.ticket_link.as_deref(),
        Some("https://linear.app/acme/issue/{ticket}")
    );
    let entry = block_on(board::post(
        &opened,
        &own,
        BoardPost {
            ticket: Some("NXS 651/x".to_owned()),
            summary: "Answer".to_owned(),
            goal: GoalChoice::NoGoal,
            ..BoardPost::default()
        },
    ))
    .unwrap()
    .entry;
    assert_eq!(
        entry.link.as_deref(),
        Some("https://linear.app/acme/issue/NXS%20651%2Fx"),
        "the key is percent-encoded"
    );

    let cleared = block_on(board::set_ticket_link(&opened, &own, "")).unwrap();
    assert_eq!(cleared.ticket_link, None);
    assert_eq!(
        block_on(board::show(&opened, &entry.key))
            .unwrap()
            .entry
            .link,
        None
    );
}
