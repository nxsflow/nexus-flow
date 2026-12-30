//! The goal tests that need an agent's database, or a database opened on the coordination space
//! alone, which only the store's own unit tests open without the feature `test-support`
//! (`crate::testing`).

use std::fs;

use nocentraldb::Value;

use super::StatusChange;
use super::{add, list, show, status, GoalError, GoalFilter, GoalPlace, GoalStatus, NewGoal};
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

/// RFC 0005: a goal's `tickets` is `null` for a reader that holds no repository space, in
/// `list` and in `show` alike.
#[test]
fn tickets_is_none_without_a_repository_space() {
    let base = scratch("goal-read-no-repository");
    let data = data_dir(&base.join("data"));
    let repo = base.join("repo");
    block_on(init(&repo, &data, keys(&data))).unwrap();
    let open = || block_on(opened::repository(&repo, &data, keys(&data))).unwrap();
    let space = block_on(requests::create(&mut open(), Some("app")))
        .unwrap()
        .coordination;
    let goal = block_on(add(
        &open(),
        NewGoal {
            title: "Ship v2".to_owned(),
            focus: Some(GoalPlace::Last),
            coordination: true,
            consumer: Some("app".to_owned()),
            ..NewGoal::default()
        },
    ))
    .unwrap();
    let alone = block_on(opened::space(space, Some(&repo), &data, keys(&data))).unwrap();

    let listed = block_on(list(&alone, &GoalFilter::default())).unwrap();
    let shown = block_on(show(&alone, &goal.key, super::GoalScope::Any)).unwrap();

    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].tickets, None);
    assert_eq!(listed[0].position, Some(1));
    assert_eq!(shown.goal.tickets, None);
    assert_eq!(shown.tickets, None);
    let _ = fs::remove_dir_all(&base);
}

/// RFC 0013, "Who changes a goal": only a person edits the title, description or `reachedWhen` of
/// a goal that is not `proposed`, in the repository space as in the coordination. The agent is
/// refused, and nothing is written.
#[test]
fn an_agent_does_not_edit_the_text_of_a_repository_goal_that_is_not_proposed() {
    let base = scratch("goal-edit-agent-later");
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
    let space = open().spaces()[0].0;
    // Another client writes the goal `later`; `nxs` would not let the agent.
    let written = block_on(open().write(&space, |w| {
        w.create(
            GOALS,
            [
                ("key", Value::from("zz.1")),
                ("title", Value::from("Set later by a person")),
                ("status", Value::from("later")),
            ],
        )
        .map(drop)
    }))
    .unwrap();

    let refused = block_on(super::edit(
        &open(),
        "zz.1",
        super::GoalEdit {
            title: Some("Reworded by an agent".to_owned()),
            ..super::GoalEdit::default()
        },
    ));

    assert!(
        matches!(refused, Err(GoalError::GoalChangeNeedsAPerson { .. })),
        "{refused:?}"
    );
    let goal = block_on(open().get(&space, GOALS, written.ids[0]))
        .unwrap()
        .unwrap();
    assert_eq!(
        goal.get::<&str>("title").unwrap(),
        Some("Set later by a person")
    );
    let _ = fs::remove_dir_all(&base);
}

/// RFC 0013, "Moving a goal to the coordination": there is no move back. The store refuses any
/// write that sets `movedTo` on a goal of a coordination space, or `movedFrom` on a goal of a
/// repository space, with `goal_move_is_one_way`, whoever writes it.
#[test]
fn the_store_refuses_a_move_back_with_goal_move_is_one_way() {
    let base = scratch("goal-move-one-way-write");
    let device = data_dir(&base.join("data"));
    let repo = base.join("repo");
    block_on(init(&repo, &device, keys(&device))).unwrap();
    let open = || block_on(opened::repository(&repo, &device, keys(&device))).unwrap();
    let coordination = block_on(requests::create(&mut open(), Some("app")))
        .unwrap()
        .coordination;
    let repository = open().spaces()[0].0;
    let goal = |space| {
        block_on(open().write(&space, |w| {
            w.create(GOALS, [("key", Value::from("zz.1"))]).map(drop)
        }))
        .unwrap()
        .ids[0]
    };
    let shared = goal(coordination);
    let local = goal(repository);
    let to = nocentraldb::Reference::new(repository.0, local);
    let from = nocentraldb::Reference::new(coordination.0, shared);

    let back = block_on(open().write(&coordination, |w| {
        w.update(GOALS, shared, [("movedTo", Value::from(to))])
    }));
    let created = block_on(open().write(&coordination, |w| {
        w.create(
            GOALS,
            [("key", Value::from("zz.2")), ("movedTo", Value::from(to))],
        )
        .map(drop)
    }));
    let from_local = block_on(open().write(&repository, |w| {
        w.update(GOALS, local, [("movedFrom", Value::from(from))])
    }));
    let forward = block_on(open().write(&repository, |w| {
        w.update(GOALS, local, [("movedTo", Value::from(from))])
    }));

    for refused in [&back.map(drop), &created.map(drop), &from_local.map(drop)] {
        assert!(
            matches!(refused, Err(crate::write::WriteError::GoalMoveIsOneWay(_))),
            "{refused:?}"
        );
    }
    assert!(
        forward.is_ok(),
        "a repository goal takes movedTo: {forward:?}"
    );
    let _ = fs::remove_dir_all(&base);
}
