//! `Engine::tickets` with `details` (NXS-526): one list that also gives each ticket the fields a
//! board shows from `show` (its description, design, acceptance criteria, closing comment,
//! dependencies, dependents, the tickets it contributes to and its notes), each as `Engine::ticket` reads it, from the same walk
//! over the space's tickets. Without `details` those fields stay empty, as `nxs ticket list`
//! prints them.

mod common;

use std::fs;

use common::{block_on, options, scratch};
use nexus_flow_facade::{
    Engine, NewNote, NewTicket, NewWork, Ticket, TicketClose, TicketQuery, TicketUpdate,
};
use nexus_flow_store::space::init;

fn engine(test: &str) -> (std::path::PathBuf, Engine) {
    let base = scratch(test);
    let setup = options(&base.join("data"));
    block_on(init(&base.join("repo"), &setup.data, setup.keys.clone())).unwrap();
    let engine = block_on(Engine::open_with(&base.join("repo"), setup)).unwrap();
    (base, engine)
}

fn new(kind: &str, title: &str) -> NewTicket {
    NewTicket {
        kind: kind.to_owned(),
        title: title.to_owned(),
        description: format!("Why {title} exists"),
        ..NewTicket::default()
    }
}

/// The fields of `ticket` that `details` fills.
type Details = (
    String,
    String,
    String,
    Option<String>,
    Vec<nexus_flow_facade::Edge>,
    Vec<nexus_flow_facade::Edge>,
    Vec<String>,
    Vec<nexus_flow_facade::Note>,
);

fn details(ticket: &Ticket) -> Details {
    (
        ticket.description.clone(),
        ticket.design.clone(),
        ticket.completion_criterion.clone(),
        ticket.closing_comment.clone(),
        ticket.deps.clone(),
        ticket.dependents.clone(),
        ticket.contributes_to.clone(),
        ticket.notes.clone(),
    )
}

#[test]
fn details_give_each_listed_ticket_the_fields_show_gives_a_board() {
    let (base, engine) = engine("engine-ticket-details");
    let epic = block_on(engine.ticket_create(new("epic", "The epic"))).unwrap();
    let first = block_on(engine.ticket_create(NewTicket {
        parent: Some(epic.key.clone()),
        design: Some("Two steps".to_owned()),
        completion_criterion: Some("It works".to_owned()),
        ..new("feature", "First")
    }))
    .unwrap();
    let second = block_on(engine.ticket_create(NewTicket {
        depends_on: vec![first.key.clone()],
        ..new("bug", "Second")
    }))
    .unwrap();
    let third = block_on(engine.ticket_create(new("chore", "Third"))).unwrap();
    block_on(engine.ticket_update(
        &third.key,
        TicketUpdate {
            add_dep: vec![first.key.clone(), second.key.clone()],
            add_contributes: vec![epic.key.clone()],
            ..TicketUpdate::default()
        },
    ))
    .unwrap();
    for body in ["Started", "Halfway"] {
        block_on(engine.ticket_note(NewNote {
            ticket: first.key.clone(),
            body: body.to_owned(),
            reply_to: None,
        }))
        .unwrap();
    }
    let pr = NewWork {
        pr: Some("https://github.com/o/r/pull/7".to_owned()),
        ..NewWork::default()
    };
    block_on(engine.ticket_work(&second.key, pr)).unwrap();
    let close = TicketClose {
        reason: "Fixed".to_owned(),
        ..TicketClose::default()
    };
    block_on(engine.ticket_close(&second.key, close)).unwrap();

    let listed = block_on(engine.tickets(TicketQuery {
        details: true,
        ..TicketQuery::default()
    }))
    .unwrap()
    .items;

    assert_eq!(listed.len(), 4);
    for ticket in &listed {
        let shown = block_on(engine.ticket(&ticket.key)).unwrap();
        assert_eq!(details(ticket), details(&shown), "{}", ticket.key);
        assert!(ticket.work.is_empty() && ticket.children.is_empty());
    }
    let first = listed.iter().find(|t| t.key == first.key).unwrap();
    assert_eq!(first.design, "Two steps");
    assert_eq!(first.notes.len(), 2);
    assert_eq!(first.dependents.len(), 2);
    let second = listed.iter().find(|t| t.key == second.key).unwrap();
    assert_eq!(second.closing_comment.as_deref(), Some("Fixed"));
    assert_eq!(second.deps.len(), 1);
    let third = listed.iter().find(|t| t.key == third.key).unwrap();
    assert_eq!(third.contributes_to, std::slice::from_ref(&epic.key));
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn without_details_the_fields_show_adds_stay_empty() {
    let (base, engine) = engine("engine-ticket-no-details");
    let first = block_on(engine.ticket_create(new("feature", "First"))).unwrap();
    block_on(engine.ticket_create(NewTicket {
        depends_on: vec![first.key.clone()],
        ..new("bug", "Second")
    }))
    .unwrap();

    let listed = block_on(engine.tickets(TicketQuery::default()))
        .unwrap()
        .items;

    assert_eq!(listed.len(), 2);
    for ticket in &listed {
        assert_eq!(
            details(ticket),
            (
                String::new(),
                String::new(),
                String::new(),
                None,
                vec![],
                vec![],
                vec![],
                vec![]
            ),
        );
    }
    fs::remove_dir_all(&base).unwrap();
}
