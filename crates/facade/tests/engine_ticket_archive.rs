//! `Engine::ticket_archive` and `Engine::ticket_unarchive` (RFC 0002, "Statuses, closing and
//! reopening", "Commands, JSON and the seam"): the seam's counterparts of `nxs ticket archive`
//! and `unarchive` hide a closed epic with its closed children, refuse one with an open child,
//! and show an archived child together with its epic.

mod common;

use std::fs;

use common::{block_on, options, scratch};
use nexus_flow_facade::{ArchiveReason, Engine, NewTicket, TicketClose};
use nexus_flow_store::space::init;

fn engine(test: &str) -> (std::path::PathBuf, Engine) {
    let base = scratch(test);
    let setup = options(&base.join("data"));
    block_on(init(&base.join("repo"), &setup.data, setup.keys.clone())).unwrap();
    let engine = block_on(Engine::open_with(&base.join("repo"), setup)).unwrap();
    (base, engine)
}

fn create(engine: &Engine, kind: &str, parent: Option<&str>) -> String {
    let new = NewTicket {
        kind: kind.to_owned(),
        title: "A ticket".to_owned(),
        description: "Why it exists".to_owned(),
        parent: parent.map(str::to_owned),
        ..NewTicket::default()
    };
    block_on(engine.ticket_create(new)).unwrap().key
}

fn cancel(engine: &Engine, key: &str) {
    let close = TicketClose {
        reason: "Not needed".to_owned(),
        resolution: Some("canceled".to_owned()),
        ..TicketClose::default()
    };
    block_on(engine.ticket_close(key, close)).unwrap();
}

#[test]
fn an_engine_archives_an_epic_and_unarchives_it_through_its_child() {
    let (base, engine) = engine("engine-ticket-archive");
    let epic = create(&engine, "epic", None);
    let child = create(&engine, "feature", Some(&epic));
    cancel(&engine, &epic);

    let refused = block_on(engine.ticket_archive(std::slice::from_ref(&epic))).unwrap();
    assert_eq!(
        refused.outcomes[0].reason,
        Some(ArchiveReason::HasOpenDescendants)
    );
    assert!(refused.affected.is_empty());
    assert_eq!(block_on(engine.ticket(&epic)).unwrap().archived_at, None);

    cancel(&engine, &child);
    let archived = block_on(engine.ticket_archive(std::slice::from_ref(&epic))).unwrap();
    assert_eq!(archived.affected, vec![epic.clone(), child.clone()]);
    assert!(block_on(engine.ticket(&child))
        .unwrap()
        .archived_at
        .is_some());

    let shown = block_on(engine.ticket_unarchive(std::slice::from_ref(&child))).unwrap();
    assert_eq!(shown.affected, vec![epic.clone(), child.clone()]);
    assert_eq!(block_on(engine.ticket(&epic)).unwrap().archived_at, None);
    fs::remove_dir_all(base).unwrap();
}
