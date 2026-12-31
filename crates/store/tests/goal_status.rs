//! NEX-146: changing a goal's status and its place in the order (RFC 0005, "Status", "The order of
//! the goals in focus"). A move writes one goal's `rank` and no other goal's: these tests read
//! every goal of the coordination space before and after a change and count the goals that differ.
//! Only a person changes a status to anything but `proposed`, or moves a goal; an agent's or a
//! sub-agent's change fails `goal_change_needs_a_person`.

mod common;

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use common::{block_on, data_dir, keys, scratch};
use nexus_flow_store::coordination_keys::GOALS;
use nexus_flow_store::data_dir::DataDir;
use nexus_flow_store::goals::{
    self, GoalEdit, GoalError, GoalPlace, GoalStatus, NewGoal, StatusChange,
};
use nexus_flow_store::id::SpaceId;
use nexus_flow_store::members::MemberKind;
use nexus_flow_store::opened::{self, Opened};
use nexus_flow_store::requests;
use nexus_flow_store::space::init;
use nocentraldb::Value;

/// Every field of a goal (RFC 0005, "The goal").
const FIELDS: [&str; 12] = [
    "key",
    "title",
    "description",
    "reachedWhen",
    "status",
    "rank",
    "statusAt",
    "statusComment",
    "owner",
    "createdAt",
    "createdBy",
    "statusBy",
];

/// Every goal of a space by its object id, with the value of each of its fields.
type Snapshot = BTreeMap<String, Vec<Option<String>>>;

/// A repository whose device created a coordination space.
struct Group {
    base: PathBuf,
    data: DataDir,
    space: SpaceId,
}

impl Group {
    fn new(test: &str) -> Group {
        let base = scratch(test);
        let data = data_dir(&base.join("data"));
        block_on(init(&base.join("repo"), &data, keys(&data))).unwrap();
        let mut opened =
            block_on(opened::repository(&base.join("repo"), &data, keys(&data))).unwrap();
        let space = block_on(requests::create(&mut opened, Some("app")))
            .unwrap()
            .coordination;
        Group { base, data, space }
    }

    fn open(&self) -> Opened {
        block_on(opened::repository(
            &self.base.join("repo"),
            &self.data,
            keys(&self.data),
        ))
        .unwrap()
    }

    /// Adds a goal in focus, last in the order, and returns its key.
    fn focus(&self, title: &str) -> String {
        let goal = block_on(goals::add(
            &self.open(),
            NewGoal {
                coordination: true,
                consumer: Some("app".to_owned()),
                title: title.to_owned(),
                focus: Some(GoalPlace::Last),
                ..NewGoal::default()
            },
        ))
        .unwrap();
        goal.key
    }

    /// Every goal of the coordination space, read through `byStatus` once per status.
    fn snapshot(&self) -> Snapshot {
        let opened = self.open();
        let mut goals = Snapshot::new();
        for status in GoalStatus::ALL {
            let objects = block_on(opened.find(
                &self.space,
                GOALS,
                "byStatus",
                vec![Value::from(status.as_str())],
            ))
            .unwrap();
            for object in objects {
                let fields = FIELDS
                    .iter()
                    .map(|f| object.get::<&str>(f).unwrap().map(str::to_owned))
                    .collect();
                goals.insert(object.id().to_string(), fields);
            }
        }
        goals
    }
}

impl Drop for Group {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

/// The ids of the goals whose fields differ between `before` and `after`.
fn changed(before: &Snapshot, after: &Snapshot) -> Vec<String> {
    after
        .iter()
        .filter(|(id, fields)| before.get(*id) != Some(*fields))
        .map(|(id, _)| id.clone())
        .collect()
}

fn moved(place: GoalPlace) -> GoalEdit {
    GoalEdit {
        place: Some(place),
        ..GoalEdit::default()
    }
}

#[test]
fn a_move_writes_one_goals_rank_and_no_other_goal() {
    let group = Group::new("goal-move-one");
    let keys: Vec<String> = ["A", "B", "C", "D", "E"]
        .iter()
        .map(|t| group.focus(t))
        .collect();
    let moves = [
        (&keys[4], GoalPlace::First),
        (&keys[0], GoalPlace::Last),
        (&keys[2], GoalPlace::Before(keys[1].clone())),
        (&keys[3], GoalPlace::After(keys[4].clone())),
    ];

    for (goal, place) in moves {
        let before = group.snapshot();
        let edited = block_on(goals::edit(&group.open(), goal, moved(place))).unwrap();
        let after = group.snapshot();

        assert_eq!(changed(&before, &after), vec![edited.id.clone()], "{goal}");
        let rank = FIELDS.iter().position(|f| *f == "rank").unwrap();
        assert_ne!(before[&edited.id][rank], after[&edited.id][rank], "{goal}");
    }
}

#[test]
fn putting_a_goal_into_focus_next_to_another_writes_that_goal_alone() {
    let group = Group::new("goal-status-one");
    let first = group.focus("First");
    group.focus("Second");
    let later = block_on(goals::add(
        &group.open(),
        NewGoal {
            coordination: true,
            consumer: Some("app".to_owned()),
            title: "Later".to_owned(),
            ..NewGoal::default()
        },
    ))
    .unwrap();

    let before = group.snapshot();
    let goal = block_on(goals::status(
        &group.open(),
        &later.key,
        StatusChange {
            status: GoalStatus::Focus,
            place: Some(GoalPlace::After(first)),
            comment: None,
        },
    ))
    .unwrap();
    let after = group.snapshot();

    assert_eq!(changed(&before, &after), vec![goal.id]);
    assert_eq!(goal.position, Some(2));
}

#[test]
fn a_goal_that_leaves_focus_loses_its_rank_and_writes_no_other_goal() {
    let group = Group::new("goal-status-leave");
    group.focus("First");
    let second = group.focus("Second");
    group.focus("Third");

    let before = group.snapshot();
    let goal = block_on(goals::status(
        &group.open(),
        &second,
        StatusChange {
            status: GoalStatus::Later,
            place: None,
            comment: None,
        },
    ))
    .unwrap();
    let after = group.snapshot();

    assert_eq!(changed(&before, &after), vec![goal.id.clone()]);
    let rank = FIELDS.iter().position(|f| *f == "rank").unwrap();
    assert_eq!(after[&goal.id][rank], None, "the rank is unset");
    assert_eq!(goal.position, None);
}

#[test]
fn only_a_person_sets_a_status_other_than_proposed_or_moves_a_goal() {
    for kind in [MemberKind::Agent, MemberKind::SubAgent] {
        for status in GoalStatus::ALL {
            let checked = goals::person_rule(kind, Some(status), false);
            if status == GoalStatus::Proposed {
                assert_eq!(checked, Ok(()), "{kind:?} sets proposed");
            } else {
                assert_eq!(
                    checked,
                    Err(GoalError::GoalChangeNeedsAPerson { kind }),
                    "{kind:?} sets {status}"
                );
            }
        }
        assert_eq!(
            goals::person_rule(kind, None, true),
            Err(GoalError::GoalChangeNeedsAPerson { kind }),
            "{kind:?} moves a goal"
        );
        assert_eq!(
            goals::person_rule(kind, None, false),
            Ok(()),
            "{kind:?} edits text"
        );
    }
    for status in GoalStatus::ALL {
        assert_eq!(
            goals::person_rule(MemberKind::Device, Some(status), true),
            Ok(())
        );
    }
}
