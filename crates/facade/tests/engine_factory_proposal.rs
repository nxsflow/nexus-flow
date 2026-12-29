//! Proposals on the seam (RFC 0013, "Commands and the seam"): `Engine::factory_propose`,
//! `factory_proposals`, `factory_proposal`, `factory_decline` and `factory_withdraw`, each the
//! counterpart of its `nxs factory` command.

mod common;

use std::fs;

use common::{block_on, options, scratch};
use nexus_flow_facade::{init_with, Engine, Error, FactoryProposalStatus, NewFactoryProposal};
use nexus_flow_store::testing::factory::write_rule;

#[test]
fn a_proposal_is_written_listed_shown_declined_and_withdrawn_through_the_engine() {
    let base = scratch("factory-proposal-seam");
    let repo = base.join("repo");
    let setup = options(&base.join("data"));
    block_on(init_with(&repo, setup.clone())).unwrap();
    block_on(write_rule(
        &repo,
        &setup.data,
        setup.keys.clone(),
        "config",
        "# Config\n\nOne.\n",
        "2026-12-28T10:00:00Z",
    ));
    let engine = block_on(Engine::open_with(&repo, setup)).unwrap();
    let new = |markdown: &str| NewFactoryProposal {
        target: "config".to_owned(),
        markdown: markdown.to_owned(),
        why: "The rule says too little.".to_owned(),
        ticket: None,
    };

    let one = block_on(engine.factory_propose(new("# Config\n\nTwo.\n"))).unwrap();
    let two = block_on(engine.factory_propose(new("# Config\n\nThree.\n"))).unwrap();
    assert_eq!(one.status, FactoryProposalStatus::Open);

    let shown = block_on(engine.factory_proposal(&one.key)).unwrap();
    assert!(shown.diff.unwrap().contains("+Two."));

    let declined = block_on(engine.factory_decline(&one.key, "Not now.")).unwrap();
    assert_eq!(declined.status, FactoryProposalStatus::Declined);
    let withdrawn = block_on(engine.factory_withdraw(&two.key)).unwrap();
    assert_eq!(withdrawn.status, FactoryProposalStatus::Withdrawn);

    let open = block_on(engine.factory_proposals(Some(FactoryProposalStatus::Open))).unwrap();
    assert!(open.is_empty());
    assert_eq!(block_on(engine.factory_proposals(None)).unwrap().len(), 2);
    match block_on(engine.factory_withdraw(&two.key)) {
        Err(Error::FactoryProposal(e)) => assert_eq!(e.code(), "factory_proposal_not_open"),
        other => panic!("a withdrawn proposal is not open: {other:?}"),
    }
    drop(engine);
    fs::remove_dir_all(&base).unwrap();
}
