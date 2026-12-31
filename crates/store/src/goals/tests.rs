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

/// What a move that stopped between its two writes left: the repository goal `zz.1`, in focus,
/// and a coordination goal with its `movedFrom`, serving `app`; a second repository record `web`.
/// Returns the database's opener, the coordination space and the two goals' ids.
fn half_moved(
    test: &str,
) -> (
    std::path::PathBuf,
    impl Fn() -> crate::opened::Opened,
    crate::id::SpaceId,
    nocentraldb::ObjectId,
    nocentraldb::ObjectId,
) {
    let base = scratch(test);
    let device = data_dir(&base.join("data"));
    let repo = base.join("repo");
    block_on(init(&repo, &device, keys(&device))).unwrap();
    let open = move || block_on(opened::repository(&repo, &device, keys(&device))).unwrap();
    let coordination = block_on(requests::create(&mut open(), Some("app")))
        .unwrap()
        .coordination;
    let local = block_on(add(
        &open(),
        NewGoal {
            title: "Ship the beta".to_owned(),
            focus: Some(GoalPlace::Last),
            ..NewGoal::default()
        },
    ))
    .unwrap();
    let local_id: nocentraldb::ObjectId = local.id.parse().unwrap();
    let repository = open().spaces()[0].0;
    let app = block_on(open().find(
        &coordination,
        requests::repositories::COLLECTION,
        requests::repositories::BY_NAME,
        Vec::new(),
    ))
    .unwrap()
    .into_iter()
    .find(|o| o.get::<&str>("name").unwrap() == Some("app"))
    .unwrap()
    .id();
    let written = block_on(open().write(&coordination, |w| {
        w.create(
            requests::repositories::COLLECTION,
            [
                ("name", Value::from("web")),
                ("space", Value::from("0".repeat(64).as_str())),
            ],
        )?;
        w.create(
            GOALS,
            [
                ("key", Value::from("zz.9")),
                ("title", Value::from("Ship the beta")),
                ("status", Value::from("focus")),
                ("consumer", Value::from(app)),
                (
                    "movedFrom",
                    Value::from(nocentraldb::Reference::new(repository.0, local_id)),
                ),
            ],
        )
        .map(drop)
    }))
    .unwrap();
    (base, open, coordination, local_id, written.ids[1])
}

/// pm, NXS-640: a move that stopped between its two writes is finished by a rerun, which takes the
/// coordination goal the first run created rather than creating a second one.
#[test]
fn a_rerun_of_a_stopped_move_finishes_it_without_a_second_coordination_goal() {
    let (base, open, coordination, local, shared) = half_moved("goal-move-rerun");

    let moved = block_on(super::move_goal(
        &open(),
        &local.to_string(),
        Some("app"),
        &[],
    ))
    .unwrap();

    assert_eq!(moved.id, shared.to_string());
    let held = block_on(list(
        &open(),
        &GoalFilter {
            all: true,
            scope: super::GoalScope::Coordination,
            ..GoalFilter::default()
        },
    ))
    .unwrap();
    assert_eq!(held.len(), 1, "{held:?}");
    let old = block_on(show(&open(), &local.to_string(), super::GoalScope::Any))
        .unwrap()
        .goal;
    assert_eq!(old.status, GoalStatus::Moved);
    assert_eq!(old.moved_to.unwrap().id, shared.to_string());
    let _ = coordination;
    let _ = fs::remove_dir_all(&base);
}

/// pm, NXS-640: a rerun that names another consumer than the coordination goal the first run
/// created is refused, naming both, and writes nothing.
#[test]
fn a_rerun_with_another_consumer_is_refused_naming_both() {
    let (base, open, _, local, _) = half_moved("goal-move-rerun-consumer");

    let refused = block_on(super::move_goal(
        &open(),
        &local.to_string(),
        Some("web"),
        &[],
    ));

    let Err(GoalError::MoveConsumerDiffers { serves, given, .. }) = &refused else {
        panic!("{refused:?}")
    };
    assert_eq!((serves.as_str(), given.as_str()), ("app", "web"));
    let old = block_on(show(&open(), &local.to_string(), super::GoalScope::Any))
        .unwrap()
        .goal;
    assert_eq!(
        old.status,
        GoalStatus::Focus,
        "a refused rerun writes nothing"
    );
    let _ = fs::remove_dir_all(&base);
}

/// pm, NXS-640: a goal in focus that moves goes last among the coordination's goals in focus,
/// whatever its rank in the repository, since an agent may move a goal but not rank one.
#[test]
fn a_moved_goal_in_focus_goes_last_among_the_coordinations() {
    let base = scratch("goal-move-last");
    let device = data_dir(&base.join("data"));
    let repo = base.join("repo");
    block_on(init(&repo, &device, keys(&device))).unwrap();
    let open = || block_on(opened::repository(&repo, &device, keys(&device))).unwrap();
    block_on(requests::create(&mut open(), Some("app"))).unwrap();
    let focus = |title: &str, coordination: bool| NewGoal {
        title: title.to_owned(),
        focus: Some(GoalPlace::Last),
        coordination,
        consumer: coordination.then(|| "app".to_owned()),
        ..NewGoal::default()
    };
    // The repository's first goal in focus takes the first rank, as the group's first does.
    let local = block_on(add(&open(), focus("Ship the beta", false))).unwrap();
    block_on(add(&open(), focus("One sign-in", true))).unwrap();
    block_on(add(&open(), focus("Faster sync", true))).unwrap();

    let moved = block_on(super::move_goal(&open(), &local.id, Some("app"), &[])).unwrap();

    assert_eq!(moved.position, Some(3), "{moved:?}");
    let _ = fs::remove_dir_all(&base);
}
