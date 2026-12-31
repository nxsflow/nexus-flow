//! NEX-145: `Engine::goal_add`, the seam's counterpart of `nxs goal add` (RFC 0005, "Where goals
//! live", "The goal", "Status"). A goal is written into the coordination space `nexus-flow.toml`
//! names, with a key minted for it there. A person's device adds it `later`, or `focus` with a
//! place; an agent adds it `proposed`, and is refused `focus` with `goal_change_needs_a_person`.
//! A repository without a coordination space is refused with `no_coordination_space`.

mod common;

use std::fs;
use std::path::PathBuf;

use common::{block_on, options, scratch};
use nexus_flow_facade::{
    init_with, DeviceKeys, Engine, Error, Goal, GoalError, GoalPlace, GoalStatus, NewGoal,
};
use nexus_flow_store::testing;

/// A repository whose member, in the data directory `data/` beside it, has run `nxs init`.
struct Repo {
    base: PathBuf,
    data: &'static str,
}

impl Repo {
    /// A repository a person's device set up.
    fn device(test: &str) -> Repo {
        let base = scratch(test);
        block_on(init_with(&base.join("repo"), options(&base.join("data")))).unwrap();
        Repo { base, data: "data" }
    }

    /// A repository an agent paired into the device's account set up with its own data
    /// directory `agent/`, as pm does: it is the first admin of the spaces it creates.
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
    }

    fn repo(&self) -> PathBuf {
        self.base.join("repo")
    }

    fn open(&self) -> Engine {
        block_on(Engine::open_with(
            &self.repo(),
            options(&self.base.join(self.data)),
        ))
        .unwrap()
    }

    /// Creates the repository's coordination space and names it in `nexus-flow.toml`.
    fn with_coordination(self) -> Repo {
        block_on(self.open().coordination_create(Some("app"))).unwrap();
        self
    }

    /// The member id the engine runs as.
    fn me(&self) -> String {
        block_on(self.open().members())
            .unwrap()
            .into_iter()
            .find(|m| m.role.as_deref() == Some("owner"))
            .expect("the member that ran nxs init has the owner record")
            .member
    }

    /// The member's tag, the same in every space.
    fn tag(&self) -> String {
        block_on(self.open().members())
            .unwrap()
            .into_iter()
            .find(|m| m.member == self.me())
            .and_then(|m| m.tag)
            .expect("the member has a tag")
    }

    fn add(&self, goal: NewGoal) -> Result<Goal, Error> {
        block_on(self.open().goal_add(goal))
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

fn titled(title: &str) -> NewGoal {
    NewGoal {
        coordination: true,
        consumer: Some("app".to_owned()),
        title: title.to_owned(),
        ..NewGoal::default()
    }
}

fn focus(title: &str, place: GoalPlace) -> NewGoal {
    NewGoal {
        coordination: true,
        consumer: Some("app".to_owned()),
        focus: Some(place),
        ..titled(title)
    }
}

fn is_rfc3339_utc(text: &str) -> bool {
    text.len() >= 20 && text.ends_with('Z') && text.as_bytes()[10] == b'T'
}

#[test]
fn a_device_adds_a_goal_later_with_every_field_it_was_given() {
    let repo = Repo::device("goal-add-later").with_coordination();
    let me = repo.me();

    let goal = repo
        .add(NewGoal {
            coordination: true,
            consumer: Some("app".to_owned()),
            title: "Win 20 paying customers for nexflow.it".to_owned(),
            description: Some("Revenue proves the product.".to_owned()),
            reached_when: Some("20 customers pay a monthly plan".to_owned()),
            owner: Some(format!("member:{me}")),
            focus: None,
            target_date: None,
            contributors: Vec::new(),
        })
        .unwrap();

    assert_eq!(goal.key, format!("{}.1", repo.tag()));
    assert_eq!(goal.title, "Win 20 paying customers for nexflow.it");
    assert_eq!(
        goal.description.as_deref(),
        Some("Revenue proves the product.")
    );
    assert_eq!(
        goal.reached_when.as_deref(),
        Some("20 customers pay a monthly plan")
    );
    assert_eq!(goal.owner, Some(format!("member:{me}")));
    assert_eq!(goal.status, GoalStatus::Later);
    assert_eq!(goal.position, None);
    assert_eq!(goal.status_comment, None);
    assert_eq!(goal.created_by.as_deref(), Some(me.as_str()));
    assert_eq!(goal.status_by.as_deref(), Some(me.as_str()));
    let created = goal.created_at.clone().unwrap();
    assert!(is_rfc3339_utc(&created), "{created}");
    assert_eq!(goal.status_at, Some(created));
    assert_eq!(goal.conflict, None, "NEX-209");
    assert_eq!(goal.tickets, Some(0));
    assert_eq!(goal.id.len(), 32, "{}", goal.id);
}

#[test]
fn a_device_adds_a_goal_in_focus_last_or_next_to_another() {
    let repo = Repo::device("goal-add-focus").with_coordination();

    let first = repo.add(focus("First", GoalPlace::Last)).unwrap();
    let second = repo.add(focus("Second", GoalPlace::Last)).unwrap();
    let before = repo
        .add(focus("Before first", GoalPlace::Before(first.key.clone())))
        .unwrap();
    let after = repo
        .add(focus("After first", GoalPlace::After(first.id.clone())))
        .unwrap();

    assert_eq!(first.status, GoalStatus::Focus);
    assert_eq!(first.position, Some(1));
    assert_eq!(second.position, Some(2));
    assert_eq!(before.position, Some(1));
    assert_eq!(after.position, Some(3));
}

#[test]
fn a_goal_placed_next_to_one_not_in_focus_is_refused() {
    let repo = Repo::device("goal-add-place-later").with_coordination();
    let later = repo.add(titled("Later")).unwrap();

    let refused = repo
        .add(focus("Next to it", GoalPlace::After(later.key.clone())))
        .unwrap_err();

    assert!(
        matches!(&refused, Error::Goal(GoalError::NotInFocus { goal }) if *goal == later.key),
        "{refused:?}"
    );
    let next = repo.add(titled("Written")).unwrap();
    assert_eq!(next.key, format!("{}.2", repo.tag()), "nothing was written");
}

#[test]
fn a_goal_placed_next_to_no_goal_fails_goal_not_found() {
    let repo = Repo::device("goal-add-place-unknown").with_coordination();

    let refused = repo
        .add(focus(
            "Next to nothing",
            GoalPlace::Before("zz.9".to_owned()),
        ))
        .unwrap_err();

    assert!(
        matches!(&refused, Error::Goal(GoalError::GoalNotFound { goal }) if goal == "zz.9"),
        "{refused:?}"
    );
}

#[test]
fn an_agent_adds_a_goal_proposed() {
    let repo = Repo::agent("goal-add-agent").with_coordination();

    let goal = repo.add(titled("A second team runs its factory")).unwrap();

    assert_eq!(goal.status, GoalStatus::Proposed);
    assert_eq!(goal.position, None);
    assert_eq!(goal.key, format!("{}.1", repo.tag()));
    assert_eq!(goal.created_by, Some(repo.me()));
}

#[test]
fn an_agent_adding_a_goal_in_focus_is_refused_and_writes_nothing() {
    let repo = Repo::agent("goal-add-agent-focus").with_coordination();

    let refused = repo
        .add(focus("In focus at once", GoalPlace::Last))
        .unwrap_err();

    assert!(
        matches!(
            refused,
            Error::Goal(GoalError::GoalChangeNeedsAPerson { .. })
        ),
        "{refused:?}"
    );
    let next = repo.add(titled("Proposed")).unwrap();
    assert_eq!(next.key, format!("{}.1", repo.tag()), "nothing was written");
}

#[test]
fn without_a_coordination_space_the_add_fails_naming_the_command_that_creates_one() {
    let repo = Repo::device("goal-add-no-coordination");

    let refused = repo.add(titled("Nowhere to live")).unwrap_err();

    assert!(
        matches!(refused, Error::Goal(GoalError::NoCoordinationSpace)),
        "{refused:?}"
    );
    assert!(
        refused
            .to_string()
            .contains("nxs space create-coordination"),
        "{refused}"
    );
}

#[test]
fn a_blank_title_or_an_owner_that_is_no_identity_is_refused() {
    let repo = Repo::device("goal-add-checks").with_coordination();

    let blank = repo.add(titled("  ")).unwrap_err();
    let two_lines = repo.add(titled("One\nTwo")).unwrap_err();
    let owner = repo
        .add(NewGoal {
            coordination: true,
            consumer: Some("app".to_owned()),
            owner: Some("carsten".to_owned()),
            ..titled("Owned")
        })
        .unwrap_err();

    assert!(
        matches!(blank, Error::Goal(GoalError::Missing { field: "title" })),
        "{blank:?}"
    );
    assert!(
        matches!(two_lines, Error::Goal(GoalError::TitleNotOneLine)),
        "{two_lines:?}"
    );
    assert!(
        matches!(&owner, Error::Goal(GoalError::NotAnIdentity { text }) if text == "carsten"),
        "{owner:?}"
    );
}

#[test]
fn the_statuses_print_as_the_rfc_names_them() {
    let all = [
        (GoalStatus::Proposed, "proposed"),
        (GoalStatus::Focus, "focus"),
        (GoalStatus::Later, "later"),
        (GoalStatus::Reached, "reached"),
        (GoalStatus::Dropped, "dropped"),
    ];
    for (status, text) in all {
        assert_eq!(status.as_str(), text);
        assert_eq!(text.parse::<GoalStatus>(), Ok(status));
    }
    assert!("done".parse::<GoalStatus>().is_err());
}
