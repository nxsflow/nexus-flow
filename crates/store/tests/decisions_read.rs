//! RFC 0003, "Reading decisions": `decisions::list` reads the index lines of the decisions a
//! filter selects, oldest first and the same day by handle, through the index of the narrowest
//! filter (`--ticket`, then `--topic`, then the date); `decisions::list_full` reads the same
//! decisions in full; `decisions::show` reads one by handle or object id and refuses an ambiguous
//! handle with the object ids it names. "Superseded by" is computed over every decision, whatever
//! the filters.

mod common;

use common::checkout::Checkout;
use common::{block_on, data_dir, keys, scratch};
use nexus_flow_store::decisions::{
    self, Decision, DecisionError, DecisionFilter, DecisionIndexLine, DecisionKey, NewDecision,
};
use nexus_flow_store::opened::{self, Opened};
use nexus_flow_store::space::init;
use nocentraldb::{ObjectId, Value};

/// A decision about `tickets` with `topics`, dated `date`, decided by the owner.
fn new(title: &str, date: &str, tickets: &[&str], topics: &[&str]) -> NewDecision {
    NewDecision {
        title: title.to_owned(),
        why: "Because it holds".to_owned(),
        instead_of: "The option not taken".to_owned(),
        topics: topics.iter().map(|t| (*t).to_owned()).collect(),
        tickets: tickets.iter().map(|t| (*t).to_owned()).collect(),
        date: Some(date.to_owned()),
        decided_by: Some("Carsten".to_owned()),
        ..NewDecision::default()
    }
}

fn add(opened: &Opened, new: NewDecision) -> Decision {
    block_on(decisions::add(opened, new)).unwrap()
}

fn list(opened: &Opened, filter: DecisionFilter) -> Vec<DecisionIndexLine> {
    block_on(decisions::list(opened, &filter)).unwrap()
}

fn handles(lines: &[DecisionIndexLine]) -> Vec<&str> {
    lines.iter().map(|l| l.handle.as_str()).collect()
}

/// A repository space without git, open on the device's database.
struct Repo {
    base: std::path::PathBuf,
    opened: Opened,
}

impl Repo {
    fn new(test: &str) -> Repo {
        let base = scratch(test);
        let data = data_dir(&base.join("data"));
        block_on(init(&base.join("repo"), &data, keys(&data))).unwrap();
        let opened = block_on(opened::repository(&base.join("repo"), &data, keys(&data))).unwrap();
        Repo { base, opened }
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.base);
    }
}

#[test]
fn the_index_is_every_decision_oldest_first_and_the_same_day_by_handle() {
    let repo = Repo::new("decisions-read-order");
    let o = &repo.opened;
    let late = add(o, new("Late", "2026-11-24", &["NEX-3"], &["store"]));
    let b = add(o, new("Bravo", "2026-11-22", &["NEX-2"], &["store"]));
    let a = add(o, new("Alpha", "2026-11-22", &["NEX-2"], &["store"]));
    let early = add(o, new("Early", "2026-11-20", &[], &["store"]));

    let lines = list(o, DecisionFilter::default());

    assert_eq!(
        handles(&lines),
        [&early.handle, &a.handle, &b.handle, &late.handle].map(String::as_str)
    );
    assert_eq!(
        lines[0],
        DecisionIndexLine {
            id: early.id.clone(),
            handle: "2026-11-20-no-ticket-early".to_owned(),
            date: "2026-11-20".to_owned(),
            tickets: "no ticket".to_owned(),
            title: "Early".to_owned(),
            in_force: true,
            on_main: Some(true),
            superseded_by: vec![],
            decided_by: "Carsten".to_owned(),
            why: "Because it holds".to_owned(),
        },
        "an index line is the decision cut to its first eight fields, and who decided and why"
    );
}

#[test]
fn current_leaves_out_superseded_decisions_and_superseded_by_looks_past_the_filters() {
    let repo = Repo::new("decisions-read-current");
    let o = &repo.opened;
    let old = add(o, new("The old rule", "2026-11-20", &["NEX-1"], &["store"]));
    let kept = add(o, new("Kept", "2026-11-21", &["NEX-1"], &["store"]));
    let mut newer = new("The new rule", "2026-11-24", &["NEX-9"], &["other"]);
    newer.supersedes = vec![old.handle.clone()];
    let newer = add(o, newer);

    let topic = |current| DecisionFilter {
        topic: Some("store".to_owned()),
        current,
        ..DecisionFilter::default()
    };
    let all = list(o, topic(false));
    assert_eq!(
        handles(&all),
        [&old.handle, &kept.handle].map(String::as_str)
    );
    assert!(!all[0].in_force);
    assert_eq!(all[0].superseded_by.len(), 1, "found outside --topic store");
    assert_eq!(all[0].superseded_by[0].id, newer.id);
    assert_eq!(all[0].superseded_by[0].handle, newer.handle);

    let current = list(o, topic(true));
    assert_eq!(handles(&current), [kept.handle.as_str()]);
}

#[test]
fn ticket_topic_and_since_select_and_combine() {
    let repo = Repo::new("decisions-read-filters");
    let o = &repo.opened;
    let one = add(o, new("One", "2026-11-20", &["NEX-6 to NEX-8"], &["store"]));
    let two = add(o, new("Two", "2026-11-22", &["NEX-7"], &["nxs", "store"]));
    let three = add(o, new("Three", "2026-11-24", &["NEX-9"], &["nxs"]));

    let filter = |ticket: Option<&str>, topic: Option<&str>, since: Option<&str>| DecisionFilter {
        ticket: ticket.map(str::to_owned),
        topic: topic.map(str::to_owned),
        since: since.map(str::to_owned),
        current: false,
    };
    let read = |f| {
        handles(&list(o, f))
            .into_iter()
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };

    assert_eq!(
        read(filter(Some("NEX-7"), None, None)),
        [one.handle.clone(), two.handle.clone()]
    );
    assert_eq!(
        read(filter(None, Some("nxs"), None)),
        [two.handle.clone(), three.handle.clone()]
    );
    assert_eq!(
        read(filter(None, None, Some("2026-11-22"))),
        [two.handle.clone(), three.handle.clone()]
    );
    assert_eq!(
        read(filter(Some("NEX-7"), Some("nxs"), None)),
        std::slice::from_ref(&two.handle)
    );
    assert_eq!(
        read(filter(Some("NEX-8"), None, Some("2026-11-21"))),
        Vec::<String>::new()
    );
    assert_eq!(
        read(filter(None, Some("nxs"), Some("2026-11-23"))),
        std::slice::from_ref(&three.handle)
    );
    assert!(read(filter(Some("NEX-99"), None, None)).is_empty());
}

#[test]
fn since_refuses_what_is_no_date() {
    let repo = Repo::new("decisions-read-since");
    let filter = DecisionFilter {
        since: Some("2026-13-01".to_owned()),
        ..DecisionFilter::default()
    };

    let err = block_on(decisions::list(&repo.opened, &filter)).unwrap_err();

    assert_eq!(
        err,
        DecisionError::NotADate {
            text: "2026-13-01".to_owned()
        }
    );
}

#[test]
fn the_full_list_and_show_read_each_decision_as_it_was_written() {
    let repo = Repo::new("decisions-read-full");
    let o = &repo.opened;
    let mut first = new(
        "The old rule",
        "2026-11-20",
        &["NEX-6 to NEX-8", "NEX-2"],
        &["store", "nxs"],
    );
    first.body = Some("## The rule\n\nAs written.\n".to_owned());
    first.pr = Some("https://github.com/nxsflow/nexus-flow/pull/9".to_owned());
    let mut old = add(o, first);
    let mut newer = new("The new rule", "2026-11-24", &["NEX-9"], &["store"]);
    newer.supersedes = vec![old.id.clone()];
    let newer = add(o, newer);

    let full = block_on(decisions::list_full(o, &DecisionFilter::default())).unwrap();

    old.superseded_by = vec![decisions::Linked {
        id: newer.id.clone(),
        handle: newer.handle.clone(),
    }];
    old.in_force = false;
    assert_eq!(full, [old.clone(), newer.clone()]);
    let by_handle = block_on(decisions::show(o, &DecisionKey::from(old.handle.as_str()))).unwrap();
    assert_eq!(by_handle, old);
    let by_id = block_on(decisions::show(o, &DecisionKey::from(newer.id.as_str()))).unwrap();
    assert_eq!(by_id, newer);
}

#[test]
fn show_refuses_an_ambiguous_handle_with_its_object_ids_and_an_unknown_key() {
    let repo = Repo::new("decisions-read-ambiguous");
    let o = &repo.opened;
    let first = add(o, new("Twice", "2026-11-20", &["NEX-1"], &["store"]));
    let second = add(o, new("Twice", "2026-11-20", &["NEX-1"], &["store"]));

    let err = block_on(decisions::show(
        o,
        &DecisionKey::from(first.handle.as_str()),
    ))
    .unwrap_err();

    let text = err.to_string();
    assert!(
        text.contains(&first.handle) && text.contains(&first.id) && text.contains(&second.id),
        "{text}"
    );
    let DecisionError::Ambiguous { handle, mut ids } = err else {
        panic!("{err:?}");
    };
    ids.sort();
    let mut expected = vec![first.id.clone(), second.id.clone()];
    expected.sort();
    assert_eq!((handle, ids), (first.handle.clone(), expected));
    let by_id = block_on(decisions::show(o, &DecisionKey::from(second.id.as_str()))).unwrap();
    assert_eq!(by_id.id, second.id);

    for key in [
        "2026-11-01-no-ticket-nothing",
        "0123456789abcdef0123456789abcdef",
    ] {
        let err = block_on(decisions::show(o, &DecisionKey::from(key))).unwrap_err();
        assert_eq!(
            err,
            DecisionError::Unknown {
                key: key.to_owned()
            }
        );
    }
}

#[test]
fn a_subject_that_links_a_ticket_of_the_space_reads_with_its_object() {
    let checkout = Checkout::new("decisions-read-subject");
    let opened = checkout.opened();
    let ticket = checkout.ticket(&opened, "The ticket it is about");
    let mut id = None;
    block_on(opened.write(&checkout.space, |w| {
        let decision = w.create(
            "decisionsDecision",
            [
                ("handle", Value::from("2026-11-24-NEX-1-linked")),
                ("date", Value::from("2026-11-24")),
                ("tickets", Value::from("NEX-1, NEX-2")),
                ("title", Value::from("Linked")),
                ("decidedBy", Value::from("Carsten")),
                ("why", Value::from("Because it holds")),
                ("insteadOf", Value::from("The option not taken")),
                ("body", Value::from("")),
                ("author", Value::from("someone")),
            ],
        )?;
        id = Some(decision);
        w.create(
            "decisionsTopic",
            [
                ("decision", Value::from(decision)),
                ("topic", Value::from("store")),
                ("date", Value::from("2026-11-24")),
            ],
        )?;
        for (label, linked) in [("NEX-1", true), ("NEX-2", false)] {
            let mut values = vec![
                ("decision", Value::from(decision)),
                ("label", Value::from(label)),
                ("date", Value::from("2026-11-24")),
            ];
            if linked {
                values.push((
                    "ticket",
                    Value::from(ticket.id.parse::<ObjectId>().unwrap()),
                ));
            }
            w.create("decisionsSubject", values)?;
        }
        Ok(())
    }))
    .unwrap();
    let id = id.unwrap().to_string();

    let read = block_on(decisions::show(&opened, &DecisionKey::from(id.as_str()))).unwrap();

    assert_eq!(read.topics, ["store"]);
    assert_eq!(read.subjects.len(), 2);
    assert_eq!(read.subjects[0].label, "NEX-1");
    assert_eq!(read.subjects[0].object.as_deref(), Some(ticket.id.as_str()));
    assert_eq!(read.subjects[0].status.as_deref(), Some("ok"));
    assert_eq!(read.subjects[0].space, None);
    assert_eq!(read.subjects[1].label, "NEX-2");
    assert_eq!(read.subjects[1].object, None);
    assert_eq!(read.subjects[1].status, None);
}

#[test]
fn an_index_line_is_on_main_once_its_pull_requests_commit_is() {
    let checkout = Checkout::new("decisions-read-on-main");
    let opened = checkout.opened();
    let mut with_pr = new("With a PR", "2026-11-24", &["NEX-1"], &["store"]);
    with_pr.pr = Some("https://github.com/nxsflow/nexus-flow/pull/77".to_owned());
    add(&opened, with_pr);
    assert_eq!(
        list(&opened, DecisionFilter::default())[0].on_main,
        Some(false)
    );

    checkout.commit("NEX-1: the change (#77)");

    assert_eq!(
        list(&checkout.opened(), DecisionFilter::default())[0].on_main,
        Some(true)
    );
    let without = checkout.without_checkout();
    assert_eq!(list(&without, DecisionFilter::default())[0].on_main, None);
}
