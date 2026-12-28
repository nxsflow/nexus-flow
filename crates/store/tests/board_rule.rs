//! NXS-651: who may write what on the board (RFC 0014, "Who may read and write what"), as `nxs`
//! and the seam apply it: a person's device does everything; the posting pm posts, replies, marks
//! its own `pr` and `ticket` entries done and closes its entries; another pm only replies; only a
//! person marks an `other` entry done, reopens an entry or moves a priority.

use nexus_flow_store::board::{self, BoardAction, BoardError, EntryKind};
use nexus_flow_store::members::MemberKind;

const ACTIONS: [BoardAction; 6] = [
    BoardAction::Post,
    BoardAction::Reply,
    BoardAction::Done,
    BoardAction::Reopen,
    BoardAction::Close,
    BoardAction::Priority,
];

const KINDS: [EntryKind; 3] = [EntryKind::Pr, EntryKind::Ticket, EntryKind::Other];

fn code(result: Result<(), BoardError>) -> &'static str {
    match result {
        Ok(()) => "yes",
        Err(e) => e.code(),
    }
}

#[test]
fn a_persons_device_may_do_everything() {
    for action in ACTIONS {
        for kind in KINDS {
            for own in [true, false] {
                assert_eq!(
                    code(board::rule(action, MemberKind::Device, kind, own)),
                    "yes",
                    "{action:?} {kind:?} own {own}"
                );
            }
        }
    }
}

#[test]
fn the_posting_pm_follows_the_rfcs_table() {
    for kind in KINDS {
        let done = if kind == EntryKind::Other {
            "board_change_needs_a_person"
        } else {
            "yes"
        };
        let expected = [
            (BoardAction::Post, "yes"),
            (BoardAction::Reply, "yes"),
            (BoardAction::Done, done),
            (BoardAction::Reopen, "board_change_needs_a_person"),
            (BoardAction::Close, "yes"),
            (BoardAction::Priority, "board_change_needs_a_person"),
        ];
        for (action, want) in expected {
            assert_eq!(
                code(board::rule(action, MemberKind::Agent, kind, true)),
                want,
                "{action:?} {kind:?}"
            );
        }
    }
}

#[test]
fn another_pm_only_replies() {
    for kind in KINDS {
        let done = if kind == EntryKind::Other {
            "board_change_needs_a_person"
        } else {
            "board_not_your_entry"
        };
        let expected = [
            (BoardAction::Reply, "yes"),
            (BoardAction::Done, done),
            (BoardAction::Reopen, "board_change_needs_a_person"),
            (BoardAction::Close, "board_not_your_entry"),
            (BoardAction::Priority, "board_change_needs_a_person"),
        ];
        for (action, want) in expected {
            assert_eq!(
                code(board::rule(action, MemberKind::Agent, kind, false)),
                want,
                "{action:?} {kind:?}"
            );
        }
    }
}

#[test]
fn a_role_session_reads_only() {
    for action in ACTIONS {
        for kind in KINDS {
            for own in [true, false] {
                assert_eq!(
                    code(board::rule(action, MemberKind::SubAgent, kind, own)),
                    "board_read_only",
                    "{action:?} {kind:?}"
                );
            }
        }
    }
}

#[test]
fn a_role_session_is_told_the_board_is_not_available_to_it_yet() {
    let refused = board::rule(
        BoardAction::Reply,
        MemberKind::SubAgent,
        EntryKind::Other,
        false,
    )
    .unwrap_err();
    let message = refused.to_string();
    assert!(
        message.contains("not available in a role session yet"),
        "{message}"
    );
}
