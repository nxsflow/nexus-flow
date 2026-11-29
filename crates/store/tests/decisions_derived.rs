//! RFC 0003, "Derived state": what supersedes a decision, found through `bySuperseded`; whether
//! it is in force, also from every supersession read once through `byDate`; and whether it is on
//! main. A decision without `pr` is on main once it is made. One with `pr` is on main when a commit
//! on the base branch has a title that ends with `(#<n>)` or starts with `Merge pull request #<n>`,
//! or, without such a commit, once its triggering ticket is on main by RFC 0002's rule. A caller
//! without a checkout gets `null`. The local git is only read: the fixtures have no remote.

mod common;

use common::block_on;
use common::checkout::Checkout;
use nexus_flow_store::decisions::{self, Decision, Derived, NewDecision};
use nexus_flow_store::opened::Opened;
use nocentraldb::{ObjectId, Value};

/// A decision about `tickets`, dated `date`, decided by the owner, with `pr` when given.
fn new(title: &str, date: &str, tickets: &[&str], pr: Option<&str>) -> NewDecision {
    NewDecision {
        title: title.to_owned(),
        why: "Because it holds".to_owned(),
        instead_of: "The option not taken".to_owned(),
        topics: vec!["decisions".to_owned()],
        tickets: tickets.iter().map(|t| (*t).to_owned()).collect(),
        pr: pr.map(str::to_owned),
        date: Some(date.to_owned()),
        decided_by: Some("Carsten".to_owned()),
        ..NewDecision::default()
    }
}

fn add(opened: &Opened, new: NewDecision) -> Decision {
    block_on(decisions::add(opened, new)).unwrap()
}

/// What is derived for the decision `id`, which the local copy holds.
fn derived(opened: &Opened, id: &str) -> Derived {
    block_on(decisions::derived(opened, id))
        .unwrap()
        .expect("the decision is in the local copy")
}

fn on_main(opened: &Opened, id: &str) -> Option<bool> {
    derived(opened, id).on_main
}

/// A decision with `pr`, written directly with one subject per `(label, ticket)`, the ticket
/// linked when given, as a read that resolves a label will write it; `tickets` lists the labels.
/// Returns its object id.
fn with_subjects(
    checkout: &Checkout,
    opened: &Opened,
    handle: &str,
    pr: &str,
    subjects: &[(&str, Option<&str>)],
) -> String {
    let labels: Vec<&str> = subjects.iter().map(|(label, _)| *label).collect();
    let mut id = None;
    block_on(opened.write(&checkout.space, |w| {
        let decision = w.create(
            "decisionsDecision",
            [
                ("handle", Value::from(handle)),
                ("date", Value::from("2026-11-24")),
                ("tickets", Value::from(labels.join(", ").as_str())),
                ("title", Value::from("Written with its subjects resolved")),
                ("decidedBy", Value::from("Carsten")),
                ("why", Value::from("Because it holds")),
                ("insteadOf", Value::from("The option not taken")),
                ("body", Value::from("")),
                ("author", Value::from("someone")),
                ("pr", Value::from(pr)),
            ],
        )?;
        id = Some(decision);
        for (label, ticket) in subjects {
            let mut values = vec![
                ("decision", Value::from(decision)),
                ("label", Value::from(*label)),
                ("date", Value::from("2026-11-24")),
            ];
            if let Some(ticket) = ticket {
                values.push(("ticket", Value::from(ticket.parse::<ObjectId>().unwrap())));
            }
            w.create("decisionsSubject", values)?;
        }
        Ok(())
    }))
    .unwrap();
    id.unwrap().to_string()
}

#[test]
fn a_decision_is_superseded_by_the_decisions_that_name_it_in_date_order() {
    let checkout = Checkout::new("decision-superseded-by");
    let opened = checkout.opened();
    let old = add(&opened, new("The old rule", "2026-11-20", &["NEX-1"], None));
    let mut later = new("A later rule", "2026-11-24", &["NEX-3"], None);
    later.supersedes = vec![old.handle.clone()];
    let later = add(&opened, later);
    let mut first = new("A first rule", "2026-11-22", &["NEX-2"], None);
    first.supersedes = vec![old.id.clone()];
    let first = add(&opened, first);

    let read = derived(&opened, &old.id);
    let handles: Vec<&str> = read
        .superseded_by
        .iter()
        .map(|l| l.handle.as_str())
        .collect();
    assert_eq!(handles, [first.handle.as_str(), later.handle.as_str()]);
    let ids: Vec<&str> = read.superseded_by.iter().map(|l| l.id.as_str()).collect();
    assert_eq!(ids, [first.id.as_str(), later.id.as_str()]);
    assert!(!read.in_force);
    assert!(derived(&opened, &later.id).superseded_by.is_empty());
    assert!(derived(&opened, &later.id).in_force);
}

#[test]
fn a_decision_superseded_by_one_not_yet_on_main_is_no_longer_in_force() {
    let checkout = Checkout::new("decision-in-force");
    let opened = checkout.opened();
    let old = add(&opened, new("The old rule", "2026-11-20", &["NEX-1"], None));
    let kept = add(&opened, new("A rule kept", "2026-11-21", &["NEX-2"], None));
    let mut newer = new(
        "The new rule",
        "2026-11-24",
        &["NEX-3"],
        Some("https://github.com/nxsflow/nexus-flow/pull/77"),
    );
    newer.supersedes = vec![old.handle.clone()];
    let newer = add(&opened, newer);

    assert_eq!(on_main(&opened, &newer.id), Some(false), "not yet on main");
    assert!(!derived(&opened, &old.id).in_force);
    assert!(derived(&opened, &newer.id).in_force);
    assert!(derived(&opened, &kept.id).in_force);

    let superseded = block_on(decisions::superseded(&opened)).unwrap();
    assert!(superseded.contains(&old.id));
    assert!(!superseded.contains(&newer.id));
    assert!(!superseded.contains(&kept.id));
    assert_eq!(superseded.len(), 1);
}

#[test]
fn an_unknown_decision_derives_nothing() {
    let checkout = Checkout::new("decision-derived-unknown");
    let opened = checkout.opened();
    let unknown = "0123456789abcdef0123456789abcdef";
    assert_eq!(
        block_on(decisions::derived(&opened, unknown)).unwrap(),
        None
    );
    assert_eq!(
        block_on(decisions::derived(&opened, "no id")).unwrap(),
        None
    );
}

#[test]
fn a_decision_without_pr_is_on_main_once_it_is_made() {
    let checkout = Checkout::new("decision-on-main-no-pr");
    let opened = checkout.opened();
    let made = add(
        &opened,
        new("No code to merge", "2026-11-24", &["NEX-1"], None),
    );
    let alone = add(&opened, new("No ticket either", "2026-11-24", &[], None));

    assert_eq!(on_main(&opened, &made.id), Some(true));
    assert_eq!(on_main(&opened, &alone.id), Some(true));
}

#[test]
fn a_decision_with_pr_is_on_main_by_the_pull_request_s_squash_or_merge_commit() {
    let checkout = Checkout::new("decision-on-main-pr");
    let opened = checkout.opened();
    let url = |n: &str| format!("https://github.com/nxsflow/nexus-flow/pull/{n}");
    let pr = |title: &str, n: &str| add(&opened, new(title, "2026-11-24", &[], Some(&url(n))));
    let squashed = pr("Squashed", "12");
    let merged = pr("Merged", "13");
    let elsewhere = pr("Named in the middle", "14");
    let longer = pr("A longer number", "15");
    let branch = pr("On a branch", "16");
    let no_number = add(
        &opened,
        new(
            "No number",
            "2026-11-24",
            &[],
            Some("https://example.com/review/abc"),
        ),
    );
    checkout.commit("NEX-9: the squash title (#12)");
    checkout.commit("Merge pull request #13 from nxsflow/a-branch");
    checkout.commit("Fix (#14) and more");
    checkout.commit("(#14) at the start");
    checkout.commit("Merge pull request #150 from nxsflow/other");
    checkout.commit("Another (#151)");
    checkout.git(&["checkout", "-q", "-b", "elsewhere"]);
    checkout.commit("Not merged (#16)");
    checkout.git(&["checkout", "-q", "main"]);

    assert_eq!(on_main(&opened, &squashed.id), Some(true));
    assert_eq!(on_main(&opened, &merged.id), Some(true));
    assert_eq!(
        on_main(&opened, &elsewhere.id),
        Some(false),
        "only at the end"
    );
    assert_eq!(
        on_main(&opened, &longer.id),
        Some(false),
        "#150 and #151 are not #15"
    );
    assert_eq!(
        on_main(&opened, &branch.id),
        Some(false),
        "not on the base branch"
    );
    assert_eq!(
        on_main(&opened, &no_number.id),
        Some(false),
        "no number: no rule"
    );
}

#[test]
fn without_the_pull_request_s_commit_a_decision_follows_its_triggering_ticket() {
    let checkout = Checkout::new("decision-on-main-ticket");
    let opened = checkout.opened();
    let merged = checkout.done(&opened, "Merged");
    let open = checkout.ticket(&opened, "Named but open");
    let pr = "https://github.com/nxsflow/nexus-flow/pull/20";
    let follows = with_subjects(
        &checkout,
        &opened,
        "2026-11-24-a-follows",
        pr,
        &[(&merged.key, Some(&merged.id))],
    );
    let not_done = with_subjects(
        &checkout,
        &opened,
        "2026-11-24-b-not-done",
        pr,
        &[(&open.key, Some(&open.id))],
    );
    let second = with_subjects(
        &checkout,
        &opened,
        "2026-11-24-c-second",
        pr,
        &[("NEX-5", None), (&merged.key, Some(&merged.id))],
    );
    let label_only = with_subjects(
        &checkout,
        &opened,
        "2026-11-24-d-label-only",
        pr,
        &[("NEX-5", None)],
    );

    assert_eq!(
        on_main(&opened, &follows),
        Some(false),
        "the ticket is not yet on main"
    );
    checkout.commit(&format!("{}: merged as a rebase", merged.key));
    checkout.commit(&format!("{}: named, but not done", open.key));

    assert_eq!(on_main(&opened, &follows), Some(true));
    assert_eq!(on_main(&opened, &not_done), Some(false));
    assert_eq!(
        on_main(&opened, &second),
        Some(false),
        "only the first subject"
    );
    assert_eq!(
        on_main(&opened, &label_only),
        Some(false),
        "no ticket to follow"
    );
}

#[test]
fn a_decision_with_no_ticket_follows_the_pull_request_s_commit_only() {
    let checkout = Checkout::new("decision-on-main-no-ticket");
    let opened = checkout.opened();
    let pr = "https://github.com/nxsflow/nexus-flow/pull/30";
    let alone = add(&opened, new("No ticket", "2026-11-24", &[], Some(pr)));
    let merged = checkout.done(&opened, "A ticket on main");
    checkout.commit(&format!("{}: merged as a rebase", merged.key));

    assert_eq!(alone.tickets, "no ticket");
    assert_eq!(on_main(&opened, &alone.id), Some(false));
    checkout.commit("The pull request (#30)");
    assert_eq!(on_main(&opened, &alone.id), Some(true));
}

#[test]
fn without_a_checkout_on_main_is_null() {
    let checkout = Checkout::new("decision-on-main-no-checkout");
    let opened = checkout.opened();
    let pr = "https://github.com/nxsflow/nexus-flow/pull/40";
    let with_pr = add(&opened, new("With a PR", "2026-11-24", &[], Some(pr)));
    let without = add(&opened, new("Without a PR", "2026-11-24", &[], None));
    checkout.commit("The pull request (#40)");

    let elsewhere = checkout.without_checkout();
    assert_eq!(on_main(&elsewhere, &with_pr.id), None);
    assert_eq!(on_main(&elsewhere, &without.id), None);
    assert!(derived(&elsewhere, &with_pr.id).in_force);
    assert_eq!(on_main(&opened, &with_pr.id), Some(true));
}

#[test]
fn a_new_decision_with_a_pr_already_merged_is_added_on_main() {
    let checkout = Checkout::new("decision-add-on-main");
    let opened = checkout.opened();
    checkout.commit("NEX-1: the change (#78)");

    let added = add(
        &opened,
        new(
            "Recorded after its PR merged",
            "2026-11-24",
            &["NEX-1"],
            Some("https://github.com/nxsflow/nexus-flow/pull/78"),
        ),
    );

    assert_eq!(added.on_main, Some(true), "add reports the derived on main");
    let pending = add(
        &opened,
        new(
            "Recorded before its PR merged",
            "2026-11-24",
            &["NEX-1"],
            Some("https://github.com/nxsflow/nexus-flow/pull/79"),
        ),
    );
    assert_eq!(pending.on_main, Some(false));
}
