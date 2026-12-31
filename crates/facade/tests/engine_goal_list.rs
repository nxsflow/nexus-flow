//! NXS-149: `Engine::goals` and `Engine::goal`, the seam's counterparts of `nxs goal list` and
//! `nxs goal show` (RFC 0005, "Public surfaces this RFC brings", "Reading the tickets that serve
//! this goal"). The list gives the goals in focus in their order, then the proposed and the later
//! ones, longest-standing first; `all` adds the reached and the dropped ones, and `statuses` keeps
//! the statuses it names. `position` is 1-based for a goal in focus and `None` otherwise, and
//! `tickets` counts this repository's tickets that serve the goal; `show` lists them.

mod common;

use std::fs;
use std::path::PathBuf;

use common::{block_on, options, scratch};
use nexus_flow_facade::{
    init_with, Engine, Error, Goal, GoalError, GoalFilter, GoalPlace, GoalStatus, NewGoal,
    NewReference, NewTicket, StatusChange, TicketQuery,
};

/// A repository with a coordination space, set up by a person's device.
struct Repo {
    base: PathBuf,
}

impl Repo {
    fn new(test: &str) -> Repo {
        let base = scratch(test);
        block_on(init_with(&base.join("repo"), options(&base.join("data")))).unwrap();
        let repo = Repo { base };
        block_on(repo.engine().coordination_create(Some("app"))).unwrap();
        repo
    }

    fn engine(&self) -> Engine {
        block_on(Engine::open_with(
            &self.base.join("repo"),
            options(&self.base.join("data")),
        ))
        .unwrap()
    }

    /// Adds a goal, in focus at `place` or `later`, and returns its key.
    fn add(&self, title: &str, place: Option<GoalPlace>) -> String {
        block_on(self.engine().goal_add(NewGoal {
            coordination: true,
            consumer: Some("app".to_owned()),
            title: title.to_owned(),
            focus: place,
            ..NewGoal::default()
        }))
        .unwrap()
        .key
    }

    fn status(&self, goal: &str, status: GoalStatus) {
        block_on(self.engine().goal_status(
            goal,
            StatusChange {
                status,
                place: None,
                comment: None,
            },
        ))
        .unwrap();
    }

    /// Creates a ticket that serves each of `goals`, and returns its key.
    fn ticket(&self, title: &str, goals: &[&str]) -> String {
        let engine = self.engine();
        let key = block_on(engine.ticket_create(NewTicket {
            kind: "feature".to_owned(),
            title: title.to_owned(),
            description: "Why it exists".to_owned(),
            ..NewTicket::default()
        }))
        .unwrap()
        .key;
        for goal in goals {
            block_on(engine.ticket_ref(
                &key,
                NewReference {
                    kind: "serves".to_owned(),
                    target: (*goal).to_owned(),
                    ..NewReference::default()
                },
            ))
            .unwrap();
        }
        key
    }

    fn goals(&self, filter: GoalFilter) -> Vec<Goal> {
        block_on(self.engine().goals(&filter)).unwrap()
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

fn keys(goals: &[Goal]) -> Vec<&str> {
    goals.iter().map(|g| g.key.as_str()).collect()
}

/// Five goals, one of each status, added so that the order of the goals in focus differs from
/// the order they were added in.
struct Five {
    repo: Repo,
    second: String,
    first: String,
    later: String,
    proposed: String,
    reached: String,
    dropped: String,
}

fn five(test: &str) -> Five {
    let repo = Repo::new(test);
    let later = repo.add("Later", None);
    let second = repo.add("Second in focus", Some(GoalPlace::Last));
    let first = repo.add("First in focus", Some(GoalPlace::First));
    let proposed = repo.add("Proposed", None);
    repo.status(&proposed, GoalStatus::Proposed);
    let reached = repo.add("Reached", None);
    repo.status(&reached, GoalStatus::Reached);
    let dropped = repo.add("Dropped", None);
    repo.status(&dropped, GoalStatus::Dropped);
    Five {
        repo,
        second,
        first,
        later,
        proposed,
        reached,
        dropped,
    }
}

#[test]
fn list_gives_the_goals_in_focus_in_their_order_then_proposed_then_later() {
    let five = five("engine-goal-list");

    let listed = five.repo.goals(GoalFilter::default());

    assert_eq!(
        keys(&listed),
        [
            five.first.as_str(),
            five.second.as_str(),
            five.proposed.as_str(),
            five.later.as_str()
        ]
    );
    let positions: Vec<Option<u32>> = listed.iter().map(|g| g.position).collect();
    assert_eq!(positions, [Some(1), Some(2), None, None]);
}

#[test]
fn all_adds_the_reached_and_dropped_goals_and_statuses_keep_the_ones_they_name() {
    let five = five("engine-goal-list-all");

    let all = five.repo.goals(GoalFilter {
        all: true,
        ..GoalFilter::default()
    });
    let named = five.repo.goals(GoalFilter {
        statuses: vec![GoalStatus::Dropped, GoalStatus::Focus],
        all: false,
        ..GoalFilter::default()
    });

    assert_eq!(
        keys(&all),
        [
            five.first.as_str(),
            five.second.as_str(),
            five.proposed.as_str(),
            five.later.as_str(),
            five.reached.as_str(),
            five.dropped.as_str()
        ]
    );
    assert_eq!(
        keys(&named),
        [
            five.first.as_str(),
            five.second.as_str(),
            five.dropped.as_str()
        ]
    );
}

#[test]
fn tickets_counts_the_repositorys_tickets_that_serve_each_goal() {
    let repo = Repo::new("engine-goal-list-tickets");
    let served = repo.add("Served", Some(GoalPlace::Last));
    let alone = repo.add("Alone", None);
    repo.ticket("One", &[&served]);
    repo.ticket("Two", &[&served]);
    repo.ticket("Neither", &[]);

    let listed = repo.goals(GoalFilter::default());

    let counts: Vec<(&str, Option<u32>)> =
        listed.iter().map(|g| (g.key.as_str(), g.tickets)).collect();
    assert_eq!(
        counts,
        [(served.as_str(), Some(2)), (alone.as_str(), Some(0))]
    );
}

#[test]
fn show_lists_the_tickets_that_serve_the_goal_as_ticket_list_goal_does() {
    let repo = Repo::new("engine-goal-show");
    let goal = repo.add("Ship v2", Some(GoalPlace::Last));
    let other = repo.add("Other", None);
    let first = repo.ticket("First", &[&goal]);
    let second = repo.ticket("Second", &[&goal, &other]);
    repo.ticket("Neither", &[]);

    let shown = block_on(repo.engine().goal(&goal)).unwrap();
    let listed = block_on(repo.engine().tickets(TicketQuery {
        goal: Some(goal.clone()),
        ..TicketQuery::default()
    }))
    .unwrap();

    assert_eq!(shown.goal.key, goal);
    assert_eq!(shown.goal.position, Some(1));
    assert_eq!(shown.goal.tickets, Some(2));
    let tickets = shown.tickets.expect("a repository space is held");
    let shown_keys: Vec<&str> = tickets.iter().map(|t| t.key.as_str()).collect();
    assert_eq!(shown_keys, [first.as_str(), second.as_str()]);
    for (ticket, listed) in tickets.iter().zip(&listed.items) {
        assert_eq!(ticket.id, listed.id);
        assert_eq!(ticket.title, listed.title);
        assert_eq!(ticket.status, listed.status);
        assert_eq!(ticket.ready, listed.derived.ready);
        assert_eq!(ticket.done, listed.derived.done);
        assert_eq!(ticket.on_main, listed.derived.on_main);
    }
}

#[test]
fn show_of_a_goal_the_space_does_not_hold_is_goal_not_found() {
    let repo = Repo::new("engine-goal-show-unknown");

    let refused = block_on(repo.engine().goal("zz.9"));

    assert!(
        matches!(refused, Err(Error::Goal(GoalError::GoalNotFound { .. }))),
        "{refused:?}"
    );
}

#[test]
fn goal_status_and_goal_edit_count_the_tickets_that_serve_the_goal() {
    let repo = Repo::new("engine-goal-status-tickets");
    let goal = repo.add("Ship v2", None);
    repo.ticket("Serves it", &[&goal]);
    let engine = repo.engine();

    let set = block_on(engine.goal_status(
        &goal,
        StatusChange {
            status: GoalStatus::Focus,
            place: None,
            comment: None,
        },
    ))
    .unwrap();
    let edited = block_on(engine.goal_edit(
        &goal,
        nexus_flow_facade::GoalEdit {
            title: Some("Ship v2 soon".to_owned()),
            ..Default::default()
        },
    ))
    .unwrap();

    assert_eq!(set.tickets, Some(1));
    assert_eq!(edited.tickets, Some(1));
}
