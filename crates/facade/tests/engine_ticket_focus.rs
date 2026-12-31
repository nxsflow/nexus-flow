//! NXS-148: the ticket reads on the seam take RFC 0005's `focus` and `goal` filters and return
//! `focus` and `focus_goal` (RFC 0005, "Ranking", "Public surfaces this RFC brings"). `focus` is
//! the seam's `Focus`, `None` for a reader without a copy of the coordination space.

mod common;

use std::fs;
use std::path::PathBuf;

use common::{block_on, options, scratch};
use nexus_flow_facade::{
    init_with, Engine, Error, Focus, GoalError, GoalPlace, NewGoal, NewReference, NewTicket,
    TicketError, TicketQuery,
};

struct Repo {
    base: PathBuf,
}

impl Repo {
    fn new(test: &str) -> Repo {
        let base = scratch(test);
        block_on(init_with(&base.join("repo"), options(&base.join("data")))).unwrap();
        Repo { base }
    }

    fn open(&self) -> Engine {
        block_on(Engine::open_with(
            &self.base.join("repo"),
            options(&self.base.join("data")),
        ))
        .unwrap()
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

fn new(title: &str, depends_on: &[&str]) -> NewTicket {
    NewTicket {
        kind: "feature".to_owned(),
        title: title.to_owned(),
        description: "Why it exists".to_owned(),
        depends_on: depends_on.iter().map(|k| (*k).to_owned()).collect(),
        ..NewTicket::default()
    }
}

fn keys(engine: &Engine, query: TicketQuery) -> Vec<String> {
    block_on(engine.tickets(query))
        .unwrap()
        .items
        .into_iter()
        .map(|t| t.key)
        .collect()
}

#[test]
fn the_ticket_reads_take_the_focus_and_goal_filters_and_return_focus_and_focus_goal() {
    let repo = Repo::new("engine-ticket-focus");
    block_on(repo.open().coordination_create(Some("app"))).unwrap();
    let engine = repo.open();
    let goal = block_on(engine.goal_add(NewGoal {
        coordination: true,
        consumer: Some("app".to_owned()),
        title: "Ship v2".to_owned(),
        focus: Some(GoalPlace::Last),
        ..NewGoal::default()
    }))
    .unwrap();
    let dependency = block_on(engine.ticket_create(new("Dependency", &[]))).unwrap();
    let lead = block_on(engine.ticket_create(new("Lead", &[&dependency.key]))).unwrap();
    block_on(engine.ticket_create(new("No goal", &[]))).unwrap();
    block_on(engine.ticket_ref(
        &lead.key,
        NewReference {
            kind: "serves".to_owned(),
            target: goal.key.clone(),
            ..NewReference::default()
        },
    ))
    .unwrap();

    let focused = keys(
        &engine,
        TicketQuery {
            focus: true,
            ..TicketQuery::default()
        },
    );
    let served = keys(
        &engine,
        TicketQuery {
            goal: Some(goal.key.clone()),
            ..TicketQuery::default()
        },
    );
    let shown = block_on(engine.ticket(&dependency.key)).unwrap();

    assert_eq!(focused, [dependency.key.clone(), lead.key.clone()]);
    assert_eq!(served, std::slice::from_ref(&lead.key));
    assert_eq!(shown.derived.focus, Some(Focus::Inherited));
    assert_eq!(shown.derived.focus_goal.map(|g| g.position), Some(1));
    let lead = block_on(engine.ticket(&lead.key)).unwrap();
    assert_eq!(lead.derived.focus, Some(Focus::Direct));
}

#[test]
fn without_a_coordination_space_focus_is_none_and_the_focus_filter_is_refused() {
    let repo = Repo::new("engine-ticket-focus-alone");
    let engine = repo.open();
    let ticket = block_on(engine.ticket_create(new("Alone", &[]))).unwrap();

    let refused = block_on(engine.tickets(TicketQuery {
        focus: true,
        ..TicketQuery::default()
    }));

    assert_eq!(
        block_on(engine.ticket(&ticket.key)).unwrap().derived.focus,
        None
    );
    assert!(
        matches!(
            refused,
            Err(Error::Ticket(TicketError::Goal(
                GoalError::NoCoordinationSpace
            )))
        ),
        "{refused:?}"
    );
}
