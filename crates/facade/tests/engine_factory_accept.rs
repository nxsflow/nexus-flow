//! Accepting and editing on the seam (RFC 0013, "Commands and the seam"): `Engine::factory_accept`
//! and `factory_edit`, the counterparts of `nxs factory accept` and `nxs factory edit`.

mod common;

use std::fs;

use common::{block_on, options, scratch};
use nexus_flow_facade::{
    init_with, Engine, Error, FactoryEdit, FactoryProposalStatus, NewFactoryProposal,
};
use nexus_flow_store::testing::factory::write_rule;

#[test]
fn a_proposal_is_accepted_and_a_rule_edited_through_the_engine() {
    let base = scratch("factory-accept-seam");
    let repo = base.join("repo");
    let setup = options(&base.join("data"));
    block_on(init_with(&repo, setup.clone())).unwrap();
    block_on(write_rule(
        &repo,
        &setup.data,
        setup.keys.clone(),
        "config",
        "# Config\n\nOne.\n\nTwo.\n",
        "2026-12-28T10:00:00Z",
    ));
    let engine = block_on(Engine::open_with(&repo, setup)).unwrap();
    let new = |markdown: &str| NewFactoryProposal {
        target: "config".to_owned(),
        markdown: markdown.to_owned(),
        why: "Better.".to_owned(),
        ticket: None,
    };
    let edit = |markdown: &str| FactoryEdit {
        target: "config".to_owned(),
        markdown: markdown.to_owned(),
        why: "A person's edit.".to_owned(),
        ticket: None,
        base_version: None,
    };

    let merges = block_on(engine.factory_propose(new("# Config\n\nUno.\n\nTwo.\n"))).unwrap();
    let conflicts = block_on(engine.factory_propose(new("# Config\n\nOne.\n\nZwei.\n"))).unwrap();
    let changed = block_on(engine.factory_edit(edit("# Config\n\nOne.\n\nDos.\n"))).unwrap();
    assert_eq!(changed.target, "config");

    let accepted = block_on(engine.factory_accept(&merges.key)).unwrap();
    assert_eq!(accepted.status, FactoryProposalStatus::Accepted);
    let shown = block_on(engine.factory_part("config", None)).unwrap();
    assert_eq!(shown.markdown, "# Config\n\nUno.\n\nDos.\n");

    match block_on(engine.factory_accept(&conflicts.key)) {
        Err(Error::FactoryProposal(e)) => assert_eq!(e.code(), "conflict"),
        other => panic!("both change the second block: {other:?}"),
    }
    drop(engine);
    fs::remove_dir_all(&base).unwrap();
}
