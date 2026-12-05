//! A write into the wrong kind of space (RFC 0001, "The model"; decided by the owner, NXS-225)
//! keeps its refusal on the ticket, goal and request write paths: each error takes the store's
//! `WriteError::WrongSpace` as a variant of its own, so a caller above the seam reads the code
//! for the kind the write needs instead of a database failure (NXS-311).

use nexus_flow_store::goals::GoalError;
use nexus_flow_store::requests::RequestError;
use nexus_flow_store::space_kind::{SpaceKind, WrongSpace};
use nexus_flow_store::tickets::TicketError;
use nexus_flow_store::write::WriteError;

fn refusal(collection: &str, space: SpaceKind, belongs_in: SpaceKind) -> WrongSpace {
    WrongSpace {
        collection: collection.to_owned(),
        space: Some(space),
        belongs_in: vec![belongs_in],
    }
}

#[test]
fn a_ticket_write_keeps_the_wrong_kind_refusal() {
    let wrong = refusal(
        "ticketsTicket",
        SpaceKind::Coordination,
        SpaceKind::Repository,
    );

    let e = TicketError::from(WriteError::WrongSpace(wrong.clone()));

    assert_eq!(e.to_string(), wrong.to_string());
    match e {
        TicketError::WrongSpace(kept) => {
            assert_eq!(kept.code(), Some("not_a_ticket_space"));
            assert_eq!(kept, wrong);
        }
        other => panic!("the refusal was flattened into {other:?}"),
    }
}

#[test]
fn a_goal_write_keeps_the_wrong_kind_refusal() {
    let wrong = refusal("goalsGoal", SpaceKind::Repository, SpaceKind::Coordination);

    let e = GoalError::from(WriteError::WrongSpace(wrong.clone()));

    assert_eq!(e.to_string(), wrong.to_string());
    match e {
        GoalError::WrongSpace(kept) => {
            assert_eq!(kept.code(), Some("not_a_coordination_space"));
            assert_eq!(kept, wrong);
        }
        other => panic!("the refusal was flattened into {other:?}"),
    }
}

#[test]
fn a_request_write_keeps_the_wrong_kind_refusal() {
    let wrong = refusal(
        "requestsRequest",
        SpaceKind::Repository,
        SpaceKind::Coordination,
    );

    let e = RequestError::from(WriteError::WrongSpace(wrong.clone()));

    assert_eq!(e.to_string(), wrong.to_string());
    match e {
        RequestError::WrongSpace(kept) => {
            assert_eq!(kept.code(), Some("not_a_coordination_space"));
            assert_eq!(kept, wrong);
        }
        other => panic!("the refusal was flattened into {other:?}"),
    }
}

