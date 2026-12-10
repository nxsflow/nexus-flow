//! `Engine::ticket_claim`, `Engine::ticket_close` and `Engine::ticket_reopen` (RFC 0002,
//! "Statuses, closing and reopening", "Commands, JSON and the seam"): the seam's counterparts of
//! `nxs ticket claim`, `close` and `reopen` take a ticket, close it with a reason and a
//! resolution, and open it again with the reason as a note; a refusal is a ticket error and
//! writes nothing.

mod common;

use std::fs;

use common::{block_on, options, scratch};
use nexus_flow_facade::{Engine, Error, NewTicket, NewWork, TicketClose, TicketError};
use nexus_flow_store::space::init;

fn engine(test: &str) -> (std::path::PathBuf, Engine) {
    let base = scratch(test);
    let setup = options(&base.join("data"));
    block_on(init(&base.join("repo"), &setup.data, setup.keys.clone())).unwrap();
    let engine = block_on(Engine::open_with(&base.join("repo"), setup)).unwrap();
    (base, engine)
}

fn new() -> NewTicket {
    NewTicket {
        kind: "feature".to_owned(),
        title: "A feature".to_owned(),
        description: "Why it exists".to_owned(),
        ..NewTicket::default()
    }
}

#[test]
fn an_engine_claims_closes_and_reopens_a_ticket() {
    let (base, engine) = engine("engine-ticket-lifecycle");
    let key = block_on(engine.ticket_create(new())).unwrap().key;
    let pr = NewWork {
        pr: Some("https://github.com/o/r/pull/7".to_owned()),
        ..NewWork::default()
    };
    block_on(engine.ticket_work(&key, pr)).unwrap();

    let claimed = block_on(engine.ticket_claim(&key, None)).unwrap();
    assert_eq!(claimed.status, "in_progress");
    assert_eq!(claimed.assignee.map(|h| h.kind).as_deref(), Some("member"));

    let close = TicketClose {
        reason: "Shipped".to_owned(),
        ..TicketClose::default()
    };
    let closed = block_on(engine.ticket_close(&key, close)).unwrap();
    assert_eq!(closed.status, "closed");
    assert_eq!(closed.resolution.as_deref(), Some("done"));
    assert_eq!(closed.closing_comment.as_deref(), Some("Shipped"));

    let reopened = block_on(engine.ticket_reopen(&key, "It broke again")).unwrap();
    assert_eq!(reopened.status, "open");
    assert_eq!(reopened.resolution, None);
    assert_eq!(reopened.notes[0].body, "It broke again");
    assert_eq!(block_on(engine.ticket(&key)).unwrap(), reopened);
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn a_refused_close_is_a_ticket_error() {
    let (base, engine) = engine("engine-ticket-close-refused");
    let key = block_on(engine.ticket_create(new())).unwrap().key;
    let close = TicketClose {
        reason: "Shipped".to_owned(),
        ..TicketClose::default()
    };

    let refused = block_on(engine.ticket_close(&key, close));

    assert!(matches!(
        refused,
        Err(Error::Ticket(TicketError::CloseNeedsWork { .. }))
    ));
    assert_eq!(block_on(engine.ticket(&key)).unwrap().status, "open");
    fs::remove_dir_all(base).unwrap();
}
