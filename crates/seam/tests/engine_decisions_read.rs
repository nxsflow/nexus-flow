//! `Engine::decisions`, `Engine::decisions_full` and `Engine::decision` (RFC 0003, "The library
//! seam"): the counterparts of `nxs decision list`, `list --full` and `show` read the index lines,
//! the full decisions a filter selects, and one decision by handle or object id; an ambiguous
//! handle is an error that lists the matches. `Engine::rules_in_force`, what `nxs prime` prints as
//! its decisions part, is the index of the decisions in force.

mod common;

use std::fs;

use common::{block_on, options, scratch};
use nexus_flow_seam::{
    Decision, DecisionError, DecisionFilter, DecisionIndexLine, DecisionKey, Engine, Error,
    NewDecision,
};
use nexus_flow_store::space::init;

fn new(title: &str, date: &str) -> NewDecision {
    NewDecision {
        title: title.to_owned(),
        why: "Because it holds".to_owned(),
        instead_of: "The option not taken".to_owned(),
        topics: vec!["decisions".to_owned()],
        tickets: vec!["NEX-6".to_owned()],
        date: Some(date.to_owned()),
        decided_by: Some("Carsten".to_owned()),
        ..NewDecision::default()
    }
}

#[test]
fn an_engine_reads_the_index_the_full_decisions_and_one_decision() {
    let base = scratch("engine-decisions-read");
    let setup = options(&base.join("data"));
    block_on(init(&base.join("repo"), &setup.data, setup.keys.clone())).unwrap();
    let engine = block_on(Engine::open_with(&base.join("repo"), setup)).unwrap();
    let mut old = block_on(engine.decision_add(new("The old rule", "2026-11-20"))).unwrap();
    let mut newer = new("The new rule", "2026-11-24");
    newer.supersedes = vec![old.handle.clone()];
    let newer = block_on(engine.decision_add(newer)).unwrap();
    old.superseded_by = newer_linked(&newer);
    old.in_force = false;

    let full = block_on(engine.decisions_full(&DecisionFilter::default())).unwrap();
    let index = block_on(engine.decisions(&DecisionFilter::default())).unwrap();
    let current = DecisionFilter {
        current: true,
        ..DecisionFilter::default()
    };
    let in_force = block_on(engine.decisions(&current)).unwrap();
    let shown = block_on(engine.decision(&DecisionKey::from(old.handle.as_str()))).unwrap();

    assert_eq!(full, [old.clone(), newer.clone()]);
    let lines: Vec<DecisionIndexLine> = full.iter().map(DecisionIndexLine::from).collect();
    assert_eq!(index, lines);
    assert_eq!(in_force, [DecisionIndexLine::from(&newer)]);
    assert_eq!(shown, old);
    fs::remove_dir_all(&base).unwrap();
}

fn newer_linked(newer: &Decision) -> Vec<nexus_flow_seam::Linked> {
    vec![nexus_flow_seam::Linked {
        id: newer.id.clone(),
        handle: newer.handle.clone(),
    }]
}

#[test]
fn an_ambiguous_handle_is_a_decision_error_that_lists_the_matches() {
    let base = scratch("engine-decision-ambiguous");
    let setup = options(&base.join("data"));
    block_on(init(&base.join("repo"), &setup.data, setup.keys.clone())).unwrap();
    let engine = block_on(Engine::open_with(&base.join("repo"), setup)).unwrap();
    let first = block_on(engine.decision_add(new("Twice", "2026-11-20"))).unwrap();
    let second = block_on(engine.decision_add(new("Twice", "2026-11-20"))).unwrap();

    let err = block_on(engine.decision(&DecisionKey::from(first.handle.as_str()))).unwrap_err();

    let Error::Decision(DecisionError::Ambiguous { handle, mut ids }) = err else {
        panic!("{err:?}");
    };
    ids.sort();
    let mut expected = vec![first.id.clone(), second.id.clone()];
    expected.sort();
    assert_eq!((handle, ids), (first.handle, expected));
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn the_rules_in_force_are_the_index_of_the_current_decisions() {
    let base = scratch("engine-rules-in-force");
    let setup = options(&base.join("data"));
    block_on(init(&base.join("repo"), &setup.data, setup.keys.clone())).unwrap();
    let engine = block_on(Engine::open_with(&base.join("repo"), setup)).unwrap();
    let old = block_on(engine.decision_add(new("The old rule", "2026-11-20"))).unwrap();
    let kept = block_on(engine.decision_add(new("A rule that holds", "2026-11-21"))).unwrap();
    let mut newer = new("The new rule", "2026-11-24");
    newer.supersedes = vec![old.handle.clone()];
    let newer = block_on(engine.decision_add(newer)).unwrap();

    let rules = block_on(engine.rules_in_force()).unwrap();

    let current = DecisionFilter {
        current: true,
        ..DecisionFilter::default()
    };
    assert_eq!(rules, block_on(engine.decisions(&current)).unwrap());
    assert_eq!(
        rules,
        [
            DecisionIndexLine::from(&kept),
            DecisionIndexLine::from(&newer)
        ]
    );
    fs::remove_dir_all(&base).unwrap();
}
