//! GENESIS in the repository space (RFC 0004, "From git into the space", "One writer from git"):
//! a change from git is merged onto the body as it stands, so an edit made in the space and a
//! change of another block on the base branch both end up in the body, and a change the body
//! already holds is not written twice; only pm, or the owner's devices where the space has no pm,
//! write changes from git, and every other member's step reports `not_writer`.
//!
//! The checkout has no remote, so its local branch `main` is the base branch.

mod common;

use std::fs;

use common::block_on;
use common::checkout::Checkout;
use nexus_flow_store::genesis_text::{self, GenesisSpace, PATH};
use nexus_flow_store::members;
use nexus_flow_store::opened::Opened;
use nexus_flow_store::testing::genesis::edit_in_space;
use nocentraldb::Value;

const FIRST: &str = "# GENESIS\n\nWe build nxs.\n\nAgents read locally.\n\nThe owner decides.\n";

fn commit_genesis(checkout: &Checkout, text: &str, title: &str) {
    let path = checkout.repo().join(PATH);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, text).unwrap();
    checkout.git(&["add", "-A"]);
    checkout.git(&["commit", "-q", "-m", title]);
}

#[test]
fn an_edit_in_the_space_and_a_change_of_another_block_both_end_up_in_the_body() {
    let checkout = Checkout::new("genesis-text-merge");
    commit_genesis(&checkout, FIRST, "Start");
    let opened = checkout.opened();
    block_on(genesis_text::copy(&opened)).unwrap();
    block_on(edit_in_space(&opened, "The owner decides.", "The owner decides, in tickets."));
    commit_genesis(&checkout, &FIRST.replace("We build nxs.", "We build nexus-flow."), "Rename");

    let copied = block_on(genesis_text::copy(&opened)).unwrap();

    assert_eq!(copied.space, GenesisSpace::Written);
    assert_eq!(
        copied.genesis.unwrap().markdown,
        "# GENESIS\n\nWe build nexus-flow.\n\nAgents read locally.\n\nThe owner decides, in tickets."
    );
}

#[test]
fn a_change_that_reached_the_base_branch_from_the_space_is_not_written_twice() {
    let checkout = Checkout::new("genesis-text-twice");
    commit_genesis(&checkout, FIRST, "Start");
    let opened = checkout.opened();
    block_on(genesis_text::copy(&opened)).unwrap();
    block_on(edit_in_space(&opened, "Agents read locally.", "Agents read locally and fast."));
    commit_genesis(
        &checkout,
        &FIRST.replace("Agents read locally.", "Agents read locally and fast."),
        "Take the edit from the space",
    );

    let copied = block_on(genesis_text::copy(&opened)).unwrap();

    assert_eq!(copied.space, GenesisSpace::Current);
    let genesis = copied.genesis.unwrap();
    assert_eq!(genesis.markdown.matches("Agents read locally and fast.").count(), 1);
    assert_eq!(genesis.subject, "Take the edit from the space");
}

/// Gives the device a role record naming `role`, as `nxs member add` writes one.
fn role(checkout: &Checkout, opened: &Opened, role: &str) {
    let me = block_on(members::list(opened)).unwrap().remove(0).member;
    let record = block_on(opened.find(
        &checkout.space,
        "spaceMember",
        "byMember",
        vec![Value::from(me.clone())],
    ))
    .unwrap()
    .remove(0)
    .id();
    block_on(opened.write(&checkout.space, |w| {
        w.update("spaceMember", record, [("role", Value::from(role))])
    }))
    .unwrap();
}

#[test]
fn a_member_that_is_neither_pm_nor_the_owner_writes_nothing_from_git() {
    let checkout = Checkout::new("genesis-text-not-writer");
    commit_genesis(&checkout, FIRST, "Start");
    let opened = checkout.opened();
    role(&checkout, &opened, "coder");

    let copied = block_on(genesis_text::copy(&opened)).unwrap();

    assert_eq!(copied.space, GenesisSpace::NotWriter);
    assert_eq!(copied.genesis, None);
}

#[test]
fn pm_writes_changes_from_git() {
    let checkout = Checkout::new("genesis-text-pm");
    commit_genesis(&checkout, FIRST, "Start");
    let opened = checkout.opened();
    role(&checkout, &opened, "pm");

    let copied = block_on(genesis_text::copy(&opened)).unwrap();

    assert_eq!(copied.space, GenesisSpace::Written);
}
