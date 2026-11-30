//! The goal tests that need an agent's database, which only the store's own unit tests open
//! without the feature `test-support` (`crate::testing`).

use std::fs;

use nocentraldb::Value;

use super::{status, GoalError, GoalStatus, StatusChange};
use crate::coordination_keys::GOALS;
use crate::members::tests::{block_on, data_dir, keys, scratch};
use crate::opened;
use crate::requests;
use crate::space::init;
use crate::testing;

/// RFC 0005 lets an agent set `proposed`, but a goal in focus that becomes `proposed` leaves the
/// order, which only a person changes: the agent is refused, and nothing is written.
#[test]
fn an_agent_does_not_take_a_goal_out_of_focus_with_proposed() {
    let base = scratch("goal-status-agent-focus");
    let device = data_dir(&base.join("data"));
    let agent = data_dir(&base.join("agent"));
    let agent_keys = agent.root().join("device.keys");
    block_on(testing::paired_agent_data_dir(
        &device,
        keys(&device),
        &agent,
        &agent_keys,
    ));
    let repo = base.join("repo");
    block_on(init(&repo, &agent, keys(&agent))).unwrap();
    let open = || block_on(opened::repository(&repo, &agent, keys(&agent))).unwrap();
    let space = block_on(requests::create(&mut open(), Some("app")))
        .unwrap()
        .coordination;
    // Another client writes the goal in focus; `nxs` would not let the agent.
    let written = block_on(open().write(&space, |w| {
        w.create(
            GOALS,
            [
                ("key", Value::from("zz.1")),
                ("title", Value::from("Put into focus by another client")),
                ("status", Value::from("focus")),
                ("rank", Value::from("i")),
            ],
        )
        .map(drop)
    }))
    .unwrap();

    let refused = block_on(status(
        &open(),
        "zz.1",
        StatusChange {
            status: GoalStatus::Proposed,
            place: None,
            comment: None,
        },
    ));

    assert!(
        matches!(refused, Err(GoalError::GoalChangeNeedsAPerson { .. })),
        "{refused:?}"
    );
    let goal = block_on(open().get(&space, GOALS, written.ids[0]))
        .unwrap()
        .unwrap();
    assert_eq!(goal.get::<&str>("status").unwrap(), Some("focus"));
    assert_eq!(goal.get::<&str>("rank").unwrap(), Some("i"));
    let _ = fs::remove_dir_all(&base);
}
