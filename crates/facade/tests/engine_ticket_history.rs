//! `Engine::ticket_history` (RFC 0002, "Commands, JSON and the seam"; RFC 0008, "The migration
//! records"): the seam's counterpart of `nxs ticket history` reads a moved ticket's v1 part from
//! its migration records, oldest first, and says that a ticket made in v2 has no v1 part and that
//! the v2 part waits for R6.

mod common;

use std::fs;

use common::{block_on, options, scratch};
use nexus_flow_facade::{Engine, NewTicket, V1Value};
use nexus_flow_store::space::init;
use nexus_flow_store::testing::moved_ticket;

#[test]
fn an_engine_reads_a_moved_tickets_v1_history_and_a_v2_tickets_wait_for_r6() {
    let base = scratch("engine-ticket-history");
    let setup = options(&base.join("data"));
    let repo = base.join("repo");
    block_on(init(&repo, &setup.data, setup.keys.clone())).unwrap();
    let moved = block_on(moved_ticket(&repo, &setup.data, setup.keys.clone()));
    let engine = block_on(Engine::open_with(&repo, setup)).unwrap();
    let made = block_on(engine.ticket_create(NewTicket {
        kind: "chore".to_owned(),
        title: "Made in v2".to_owned(),
        description: "Why it exists".to_owned(),
        ..NewTicket::default()
    }))
    .unwrap();

    let history = block_on(engine.ticket_history(&moved)).unwrap();
    let v2 = block_on(engine.ticket_history(&made.key)).unwrap();

    assert_eq!(history.key, moved);
    assert_eq!(history.v1_id.as_deref(), Some("ab.1"));
    let v1 = history.v1.expect("a moved ticket has a v1 part");
    let origins: Vec<&str> = v1.iter().map(|c| c.origin.as_str()).collect();
    assert_eq!(origins, ["op-a", "op-c", "op-d"]);
    let authors: Vec<_> = v1.iter().map(|c| c.author.as_deref()).collect();
    assert_eq!(authors, [Some("ana"), Some("ben"), Some("ben")]);
    let retitled = Some(V1Value::Text("Retitled".to_owned()));
    let values: Vec<_> = v1.iter().map(|c| c.value.clone()).collect();
    assert_eq!(values, [None, retitled.clone(), retitled]);
    assert_eq!(history.waits_for, "R6");
    assert_eq!(v2.v1, None, "a ticket made in v2 has no v1 part");
    assert_eq!(v2.waits_for, "R6");
    drop(engine);
    let _ = fs::remove_dir_all(&base);
}
