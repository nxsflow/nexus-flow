//! NXS-651: an entry's thread and its changes by a person (RFC 0014, "The reply", "Who may read and
//! write what"): a reply, done, reopen, close and a new priority, each of the last four with a
//! `state` reply that records the new value and the reason; whose turn it is; and the transitions
//! `nxs` refuses with `board_transition_not_allowed`. The record of a change carries the new
//! state or priority in fields of its own, so a reader never parses it from the body.

mod common;

use common::block_on;
use common::checkout::Checkout;
use nexus_flow_store::board::{
    self, BoardChange, BoardDetail, BoardFilter, BoardPost, EntryState, GoalChoice, ReplyKind,
    Side, Turn,
};
use nexus_flow_store::opened::Opened;
use nexus_flow_store::requests::{self, Repository};

fn coordinated(test: &str) -> Checkout {
    let checkout = Checkout::new(test);
    block_on(requests::create(&mut checkout.opened(), Some("app"))).unwrap();
    checkout
}

fn own(opened: &Opened) -> Repository {
    block_on(requests::own_repository(opened)).unwrap()
}

fn post(opened: &Opened, summary: &str) -> BoardDetail {
    block_on(board::post(
        opened,
        &own(opened),
        BoardPost {
            ticket: Some("NXS-651".to_owned()),
            summary: summary.to_owned(),
            priority: 2,
            goal: GoalChoice::NoGoal,
            ..BoardPost::default()
        },
    ))
    .unwrap()
}

fn change(opened: &Opened, key: &str, change: BoardChange) -> BoardDetail {
    block_on(board::change(opened, Some(&own(opened)), key, change)).unwrap()
}

#[test]
fn a_reply_by_a_person_asks_back_and_gives_pm_the_turn() {
    let checkout = coordinated("board-reply");
    let opened = checkout.opened();
    let key = post(&opened, "Answer").entry.key;

    let shown = block_on(board::reply(
        &opened,
        Some(&own(&opened)),
        &key,
        "Which option?",
    ))
    .unwrap();

    assert_eq!(shown.entry.turn, Some(Turn::Pm));
    assert!(!shown.entry.shown, "pm's turn: not on the owner's board");
    assert_eq!(shown.entry.waiting_since, None);
    assert_eq!(shown.entry.replies, 1);
    let reply = &shown.thread[0];
    assert_eq!(reply.kind, ReplyKind::Reply);
    assert_eq!(reply.body, "Which option?");
    assert_eq!(reply.side, Side::Person);
    assert_eq!(reply.author.role.as_deref(), Some("owner"));
    assert!(reply.at.ends_with('Z'));
    assert!(
        block_on(board::list(&opened, None, &BoardFilter::default()))
            .unwrap()
            .is_empty()
    );
    let mine = BoardFilter {
        mine: true,
        ..BoardFilter::default()
    };
    let listed = block_on(board::list(&opened, Some(&own(&opened)), &mine)).unwrap();
    assert_eq!(
        listed.len(),
        1,
        "--mine lists the repository's open entries with either turn"
    );

    let refused = block_on(board::reply(&opened, None, &key, " ")).unwrap_err();
    assert_eq!(refused.code(), "missing");
}

#[test]
fn done_reopen_and_close_move_the_state_with_a_state_reply() {
    let checkout = coordinated("board-state");
    let opened = checkout.opened();
    let key = post(&opened, "Answer").entry.key;

    let done = change(
        &opened,
        &key,
        BoardChange::Done {
            comment: Some("Answered in the ticket".to_owned()),
        },
    );
    assert_eq!(done.entry.state, EntryState::Done);
    assert_eq!(done.entry.turn, None);
    assert!(!done.entry.shown);
    assert_eq!(
        done.entry.state_at.as_deref().map(|t| t.ends_with('Z')),
        Some(true)
    );
    assert_eq!(
        done.entry.state_by.as_ref().and_then(|p| p.role.as_deref()),
        Some("owner")
    );
    let record = done.thread.last().unwrap();
    assert_eq!(record.kind, ReplyKind::State);
    assert_eq!(record.body, "done: Answered in the ticket");
    assert_eq!(done.entry.replies, 0, "a state record is no reply");

    let reopened = change(
        &opened,
        &key,
        BoardChange::Reopen {
            reason: "Not answered yet".to_owned(),
        },
    );
    assert_eq!(reopened.entry.state, EntryState::Open);
    assert_eq!(reopened.entry.turn, Some(Turn::Owner));
    assert_eq!(
        reopened.thread.last().unwrap().body,
        "open: Not answered yet"
    );

    let closed = change(
        &opened,
        &key,
        BoardChange::Close {
            reason: "Withdrawn".to_owned(),
        },
    );
    assert_eq!(closed.entry.state, EntryState::Closed);
    assert_eq!(closed.thread.len(), 3);

    let all = BoardFilter {
        all: true,
        ..BoardFilter::default()
    };
    assert_eq!(block_on(board::list(&opened, None, &all)).unwrap().len(), 1);
}

#[test]
fn a_transition_the_rule_has_no_row_for_is_refused_with_the_state() {
    let checkout = coordinated("board-transition");
    let opened = checkout.opened();
    let key = post(&opened, "Answer").entry.key;
    let reopen = BoardChange::Reopen {
        reason: "again".to_owned(),
    };

    let refused = block_on(board::change(&opened, None, &key, reopen.clone())).unwrap_err();
    assert_eq!(refused.code(), "board_transition_not_allowed");
    assert_eq!(refused.state(), Some(EntryState::Open));

    change(
        &opened,
        &key,
        BoardChange::Close {
            reason: "gone".to_owned(),
        },
    );
    for refused_change in [BoardChange::Done { comment: None }, reopen] {
        let refused = block_on(board::change(&opened, None, &key, refused_change)).unwrap_err();
        assert_eq!(refused.code(), "board_transition_not_allowed");
        assert_eq!(refused.state(), Some(EntryState::Closed));
    }
    for needs_reason in [
        BoardChange::Close {
            reason: " ".to_owned(),
        },
        BoardChange::Reopen {
            reason: String::new(),
        },
    ] {
        let refused = block_on(board::change(&opened, None, &key, needs_reason)).unwrap_err();
        assert_eq!(refused.code(), "missing");
    }
}

#[test]
fn a_person_moves_the_priority_with_a_state_reply() {
    let checkout = coordinated("board-priority");
    let opened = checkout.opened();
    let key = post(&opened, "Answer").entry.key;

    let moved = change(
        &opened,
        &key,
        BoardChange::Priority {
            priority: 0,
            reason: Some("Blocks G2".to_owned()),
        },
    );
    assert_eq!(moved.entry.priority, 0);
    assert_eq!(moved.thread.last().unwrap().body, "P0: Blocks G2");
    assert_eq!(moved.thread.last().unwrap().kind, ReplyKind::State);

    let bare = change(
        &opened,
        &key,
        BoardChange::Priority {
            priority: 4,
            reason: None,
        },
    );
    assert_eq!(bare.thread.last().unwrap().body, "P4");
    let refused = block_on(board::change(
        &opened,
        None,
        &key,
        BoardChange::Priority {
            priority: 7,
            reason: None,
        },
    ))
    .unwrap_err();
    assert_eq!(refused.code(), "priority_invalid");
}

#[test]
fn an_unknown_entry_is_not_found() {
    let checkout = coordinated("board-not-found");
    let opened = checkout.opened();
    let refused = block_on(board::show(&opened, "zz.9")).unwrap_err();
    assert_eq!(refused.code(), "entry_not_found");
}

#[test]
fn a_state_reply_records_the_new_state_or_priority_in_fields_of_its_own() {
    let checkout = coordinated("board-thread-structured");
    let opened = checkout.opened();
    let key = post(&opened, "Pick an option").entry.key;

    let prioritized = change(
        &opened,
        &key,
        BoardChange::Priority {
            priority: 0,
            reason: Some("P1 waits".to_owned()),
        },
    );
    let record = prioritized.thread.last().unwrap();
    assert_eq!(record.kind, ReplyKind::State);
    assert_eq!(record.priority, Some(0));
    assert_eq!(record.state, None);

    let done = change(
        &opened,
        &key,
        BoardChange::Done {
            comment: Some("P0 shipped".to_owned()),
        },
    );
    let record = done.thread.last().unwrap();
    assert_eq!(record.state, Some(EntryState::Done));
    assert_eq!(record.priority, None);

    let reply = block_on(board::reply(&opened, Some(&own(&opened)), &key, "P2 next?")).unwrap();
    let record = reply.thread.last().unwrap();
    assert_eq!((record.state, record.priority), (None, None));
}
