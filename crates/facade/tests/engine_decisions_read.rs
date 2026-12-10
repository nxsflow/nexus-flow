//! `Engine::decisions`, `Engine::decisions_full` and `Engine::decision` (RFC 0003, "The library
//! seam"): the counterparts of `nxs decision list`, `list --full` and `show` read the index lines,
//! the full decisions a filter selects, and one decision by handle or object id; an ambiguous
//! handle is an error that lists the matches. `Engine::rules_in_force`, what `nxs prime` prints as
//! its decisions part, is the index of the decisions in force; given topics, only those in force
//! with one of them or with the topic `all`, in the same order.

mod common;

use std::fs;

use common::{block_on, options, scratch};
use nexus_flow_facade::{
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

fn newer_linked(newer: &Decision) -> Vec<nexus_flow_facade::Linked> {
    vec![nexus_flow_facade::Linked {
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

    let rules = block_on(engine.rules_in_force(&[])).unwrap();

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

fn with_topics(title: &str, date: &str, topics: &[&str]) -> NewDecision {
    NewDecision {
        topics: topics.iter().map(|t| (*t).to_owned()).collect(),
        ..new(title, date)
    }
}

#[test]
fn the_rules_in_force_of_topics_are_those_with_one_of_them_or_with_all() {
    let base = scratch("engine-rules-in-force-topics");
    let setup = options(&base.join("data"));
    block_on(init(&base.join("repo"), &setup.data, setup.keys.clone())).unwrap();
    let engine = block_on(Engine::open_with(&base.join("repo"), setup)).unwrap();
    let add = |d: NewDecision| block_on(engine.decision_add(d)).unwrap();
    let old = add(with_topics("An old review rule", "2026-11-19", &["review"]));
    let review = add(with_topics("A review rule", "2026-11-20", &["review"]));
    let tickets = add(with_topics("A ticket rule", "2026-11-21", &["tickets"]));
    let everyone = add(with_topics("A rule for everyone", "2026-11-22", &["all"]));
    let both = add(with_topics(
        "A rule on two",
        "2026-11-23",
        &["rfc", "review"],
    ));
    let mut newer = with_topics("The new tickets rule", "2026-11-24", &["tickets"]);
    newer.supersedes = vec![old.handle.clone()];
    let newer = add(newer);
    let topics = |list: &[&str]| -> Vec<String> { list.iter().map(|t| (*t).to_owned()).collect() };

    let of_review = block_on(engine.rules_in_force(&topics(&["review"]))).unwrap();
    let of_two = block_on(engine.rules_in_force(&topics(&["tickets", "rfc"]))).unwrap();
    let of_none = block_on(engine.rules_in_force(&topics(&["nothing"]))).unwrap();
    let every = block_on(engine.rules_in_force(&[])).unwrap();

    let line = DecisionIndexLine::from;
    assert_eq!(
        of_review,
        [line(&review), line(&everyone), line(&both)],
        "the superseded review rule is not in force"
    );
    assert_eq!(
        of_two,
        [line(&tickets), line(&everyone), line(&both), line(&newer)]
    );
    assert_eq!(of_none, [line(&everyone)], "all is never hidden");
    assert_eq!(
        every.len(),
        5,
        "no topics, every decision in force: {every:?}"
    );
    fs::remove_dir_all(&base).unwrap();
}
