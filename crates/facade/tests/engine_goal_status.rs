//! NEX-146: `Engine::goal_status` and `Engine::goal_edit`, the seam's counterparts of
//! `nxs goal status` and `nxs goal edit` (RFC 0005, "Status", "The order of the goals in focus").
//! A person's device sets any status, puts a goal into focus last or next to another, and moves a
//! goal in focus; a goal that leaves focus loses its place and comes back last. An agent may set
//! `proposed` and edit a goal's text, and anything else fails `goal_change_needs_a_person`. No
//! goal is ever deleted: a `dropped` goal stays readable.

mod common;

use std::fs;
use std::path::PathBuf;

use common::{block_on, options, scratch};
use nexus_flow_facade::{
    init_with, DeviceKeys, Engine, Error, Goal, GoalEdit, GoalError, GoalPlace, GoalStatus,
    NewGoal, StatusChange,
};
use nexus_flow_store::testing;

/// A repository with a coordination space, set up by a person's device in `data/`, or by pm, an
/// agent paired into the device's account, in `agent/`.
struct Repo {
    base: PathBuf,
    data: &'static str,
}

impl Repo {
    fn new(test: &str) -> Repo {
        let base = scratch(test);
        block_on(init_with(&base.join("repo"), options(&base.join("data")))).unwrap();
        Repo { base, data: "data" }.with_coordination()
    }

    /// A repository pm set up with its own data directory: it is the first admin of the spaces it
    /// creates, the coordination space among them.
    fn agent(test: &str) -> Repo {
        let base = scratch(test);
        let device = options(&base.join("data"));
        let agent = options(&base.join("agent"));
        let DeviceKeys::File(keys) = &agent.keys else {
            panic!("a test keeps its keys in a file")
        };
        block_on(testing::paired_agent_data_dir(
            &device.data,
            device.keys.clone(),
            &agent.data,
            keys,
        ));
        block_on(init_with(&base.join("repo"), options(&base.join("agent")))).unwrap();
        Repo {
            base,
            data: "agent",
        }
        .with_coordination()
    }

    fn with_coordination(self) -> Repo {
        block_on(self.device().coordination_create(Some("app"))).unwrap();
        self
    }

    /// The engine of the member that set the repository up.
    fn device(&self) -> Engine {
        block_on(Engine::open_with(
            &self.base.join("repo"),
            options(&self.base.join(self.data)),
        ))
        .unwrap()
    }

    fn add(&self, title: &str, focus: bool) -> Goal {
        block_on(self.device().goal_add(NewGoal {
            coordination: true,
            consumer: Some("app".to_owned()),
            title: title.to_owned(),
            focus: focus.then_some(GoalPlace::Last),
            ..NewGoal::default()
        }))
        .unwrap()
    }

    fn status(&self, goal: &str, status: GoalStatus, place: Option<GoalPlace>) -> Goal {
        block_on(self.device().goal_status(
            goal,
            StatusChange {
                status,
                place,
                comment: None,
            },
        ))
        .unwrap()
    }

    fn edit(&self, goal: &str, edit: GoalEdit) -> Result<Goal, Error> {
        block_on(self.device().goal_edit(goal, edit))
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

fn moved(place: GoalPlace) -> GoalEdit {
    GoalEdit {
        place: Some(place),
        ..GoalEdit::default()
    }
}

fn needs_a_person(result: Result<Goal, Error>) {
    assert!(
        matches!(
            result,
            Err(Error::Goal(GoalError::GoalChangeNeedsAPerson { .. }))
        ),
        "{result:?}"
    );
}

#[test]
fn a_person_sets_a_status_with_a_comment_and_the_goal_records_who_and_when() {
    let repo = Repo::new("goal-status-set");
    let goal = repo.add("Win 20 paying customers", true);

    let reached = block_on(repo.device().goal_status(
        &goal.key,
        StatusChange {
            status: GoalStatus::Reached,
            place: None,
            comment: Some("20 paying on 2027-03-02".to_owned()),
        },
    ))
    .unwrap();

    assert_eq!(reached.id, goal.id);
    assert_eq!(reached.status, GoalStatus::Reached);
    assert_eq!(reached.position, None);
    assert_eq!(
        reached.status_comment.as_deref(),
        Some("20 paying on 2027-03-02")
    );
    assert_eq!(reached.status_by, goal.created_by);
    assert!(reached.status_at >= goal.status_at, "{reached:?}");

    let later = repo.status(&goal.id, GoalStatus::Later, None);
    assert_eq!(later.status, GoalStatus::Later);
    assert_eq!(
        later.status_comment, None,
        "a change without a reason clears the old one"
    );
}

#[test]
fn focus_puts_a_goal_last_or_next_to_a_goal_in_focus() {
    let repo = Repo::new("goal-status-focus");
    let first = repo.add("First", true);
    let second = repo.add("Second", true);
    let last = repo.add("Last", false);
    let before = repo.add("Before second", false);
    let after = repo.add("After first", false);

    assert_eq!(
        repo.status(&last.key, GoalStatus::Focus, None).position,
        Some(3)
    );
    let placed = repo.status(
        &before.key,
        GoalStatus::Focus,
        Some(GoalPlace::Before(second.key.clone())),
    );
    assert_eq!(placed.position, Some(2));
    let placed = repo.status(
        &after.key,
        GoalStatus::Focus,
        Some(GoalPlace::After(first.id.clone())),
    );
    assert_eq!(placed.position, Some(2));
}

#[test]
fn a_goal_that_leaves_focus_comes_back_last() {
    let repo = Repo::new("goal-status-back");
    let first = repo.add("First", true);
    repo.add("Second", true);

    repo.status(&first.key, GoalStatus::Later, None);
    let back = repo.status(&first.key, GoalStatus::Focus, None);

    assert_eq!(back.position, Some(2));
}

#[test]
fn a_place_needs_the_status_focus() {
    let repo = Repo::new("goal-status-place");
    let first = repo.add("First", true);
    let later = repo.add("Later", false);

    let refused = block_on(repo.device().goal_status(
        &later.key,
        StatusChange {
            status: GoalStatus::Dropped,
            place: Some(GoalPlace::After(first.key.clone())),
            comment: None,
        },
    ));

    assert!(
        matches!(refused, Err(Error::Goal(GoalError::PlaceNeedsFocus))),
        "{refused:?}"
    );
}

#[test]
fn edit_moves_a_goal_in_focus_first_last_before_or_after_another() {
    let repo = Repo::new("goal-edit-move");
    let a = repo.add("A", true);
    let b = repo.add("B", true);
    let c = repo.add("C", true);

    assert_eq!(
        repo.edit(&c.key, moved(GoalPlace::First)).unwrap().position,
        Some(1)
    );
    assert_eq!(
        repo.edit(&c.key, moved(GoalPlace::Last)).unwrap().position,
        Some(3)
    );
    let before = repo.edit(&c.key, moved(GoalPlace::Before(b.key.clone())));
    assert_eq!(before.unwrap().position, Some(2));
    let after = repo.edit(&a.key, moved(GoalPlace::After(b.id.clone())));
    assert_eq!(after.unwrap().position, Some(3));
}

#[test]
fn edit_refuses_to_move_a_goal_not_in_focus_or_next_to_itself() {
    let repo = Repo::new("goal-edit-refused");
    let a = repo.add("A", true);
    let later = repo.add("Later", false);

    let not_in_focus = repo.edit(&later.key, moved(GoalPlace::First)).unwrap_err();
    let itself = repo
        .edit(&a.key, moved(GoalPlace::Before(a.key.clone())))
        .unwrap_err();

    assert!(
        matches!(&not_in_focus, Error::Goal(GoalError::NotInFocus { goal }) if *goal == later.key),
        "{not_in_focus:?}"
    );
    assert!(
        matches!(itself, Error::Goal(GoalError::PlaceNextToItself)),
        "{itself:?}"
    );
}

#[test]
fn edit_changes_the_text_fields_and_a_blank_one_unsets_it() {
    let repo = Repo::new("goal-edit-text");
    let goal = repo.add("Old title", false);

    let edited = repo
        .edit(
            &goal.key,
            GoalEdit {
                title: Some("New title".to_owned()),
                description: Some("Why it matters.".to_owned()),
                reached_when: Some("It is checked".to_owned()),
                owner: Some(format!("member:{}", goal.created_by.clone().unwrap())),
                place: None,
                target_date: None,
                consumer: None,
            },
        )
        .unwrap();
    assert_eq!(edited.title, "New title");
    assert_eq!(edited.description.as_deref(), Some("Why it matters."));
    assert_eq!(edited.reached_when.as_deref(), Some("It is checked"));
    assert!(edited.owner.is_some());
    assert_eq!(edited.status_at, goal.status_at, "the status is untouched");

    let cleared = repo
        .edit(
            &goal.key,
            GoalEdit {
                description: Some(String::new()),
                ..GoalEdit::default()
            },
        )
        .unwrap();
    assert_eq!(cleared.description, None);
    assert_eq!(cleared.title, "New title");
}

#[test]
fn edit_checks_its_fields_and_needs_something_to_change() {
    let repo = Repo::new("goal-edit-checks");
    let goal = repo.add("A goal", false);

    let blank = repo.edit(
        &goal.key,
        GoalEdit {
            title: Some(" ".to_owned()),
            ..GoalEdit::default()
        },
    );
    let owner = repo.edit(
        &goal.key,
        GoalEdit {
            owner: Some("carsten".to_owned()),
            ..GoalEdit::default()
        },
    );
    let nothing = repo.edit(&goal.key, GoalEdit::default());
    let unknown = repo.edit("zz.9", moved(GoalPlace::First));

    assert!(
        matches!(
            blank,
            Err(Error::Goal(GoalError::Missing { field: "title" }))
        ),
        "{blank:?}"
    );
    assert!(
        matches!(owner, Err(Error::Goal(GoalError::NotAnIdentity { .. }))),
        "{owner:?}"
    );
    assert!(
        matches!(nothing, Err(Error::Goal(GoalError::NothingToChange))),
        "{nothing:?}"
    );
    assert!(
        matches!(&unknown, Err(Error::Goal(GoalError::GoalNotFound { goal })) if goal == "zz.9"),
        "{unknown:?}"
    );
}

#[test]
fn an_agent_sets_proposed_and_edits_text_but_changes_nothing_else() {
    let repo = Repo::agent("goal-status-agent");
    let goal = repo.add("Proposed by pm", false);
    assert_eq!(goal.status, GoalStatus::Proposed);
    let agent = repo.device();

    for status in [
        GoalStatus::Focus,
        GoalStatus::Later,
        GoalStatus::Reached,
        GoalStatus::Dropped,
    ] {
        needs_a_person(block_on(agent.goal_status(
            &goal.key,
            StatusChange {
                status,
                place: None,
                comment: None,
            },
        )));
    }
    needs_a_person(block_on(agent.goal_edit(&goal.key, moved(GoalPlace::Last))));
    needs_a_person(block_on(agent.goal_edit(
        &goal.key,
        GoalEdit {
            title: Some("Retitled and moved".to_owned()),
            place: Some(GoalPlace::First),
            ..GoalEdit::default()
        },
    )));

    let edited = block_on(agent.goal_edit(
        &goal.key,
        GoalEdit {
            reached_when: Some("A second team ships".to_owned()),
            ..GoalEdit::default()
        },
    ))
    .unwrap();
    assert_eq!(edited.title, "Proposed by pm", "a refusal writes nothing");
    assert_eq!(
        edited.status,
        GoalStatus::Proposed,
        "a refusal writes nothing"
    );
    let proposed = block_on(agent.goal_status(
        &goal.key,
        StatusChange {
            status: GoalStatus::Proposed,
            place: None,
            comment: Some("Still to decide".to_owned()),
        },
    ))
    .unwrap();
    assert_eq!(proposed.status, GoalStatus::Proposed);
    assert_eq!(proposed.status_comment.as_deref(), Some("Still to decide"));
}

#[test]
fn a_dropped_goal_stays_readable_by_its_key() {
    let repo = Repo::new("goal-status-dropped");
    let goal = repo.add("Written by mistake", false);

    let dropped = repo.status(&goal.key, GoalStatus::Dropped, None);
    assert_eq!(dropped.status, GoalStatus::Dropped);

    let read = repo
        .edit(
            &goal.key,
            GoalEdit {
                reached_when: Some("Never".to_owned()),
                ..GoalEdit::default()
            },
        )
        .unwrap();
    assert_eq!(read.id, goal.id);
    assert_eq!(read.status, GoalStatus::Dropped);
    assert_eq!(read.title, "Written by mistake");
}
