//! NXS-427: the mapping of a Linear snapshot onto RFC 0002's ticket model, as pm decided it, on
//! fixture snapshots.

use nexus_flow_store::migration::closed::{Base, BaseCommit};
use nexus_flow_store::migration::linear::{
    Held, HeldTicket, LinkChange, NewTicket, NewWork, WorkKind,
};
use nexus_flow_store::migration::replay::Field;
use serde_json::{json, Value};

use super::plan::{plan, Plan, PlanError};
use super::report::ImportEntry;
use super::snapshot::{parse, Snapshot};

/// An issue `NXS-<n>` in the state `kind`, with nothing else set.
fn issue(n: u64, kind: &str) -> Value {
    let name = match kind {
        "backlog" => "Backlog",
        "unstarted" => "Todo",
        "started" => "In Progress",
        "completed" => "Done",
        "canceled" => "Canceled",
        "duplicate" => "Duplicate",
        other => other,
    };
    json!({
        "id": format!("uuid-{n}"),
        "identifier": format!("NXS-{n}"),
        "number": n,
        "url": format!("https://linear.app/nocentraldb/issue/NXS-{n}/slug"),
        "title": format!("Ticket {n}"),
        "description": format!("Why {n}."),
        "priority": 0,
        "state": {"name": name, "type": kind},
        "labels": [],
        "project": null,
        "parent": null,
        "assignee": null,
        "creator": "Ada Example",
        "created_at": format!("2026-11-{:02}T10:00:00.000Z", n % 28 + 1),
        "updated_at": "2026-12-01T10:00:00.000Z",
        "completed_at": (kind == "completed").then_some("2026-12-02T10:00:00.000Z"),
        "canceled_at": (kind == "canceled" || kind == "duplicate").then_some("2026-12-03T10:00:00.000Z"),
        "due_date": null,
        "relations": [],
        "comments": []
    })
}

fn snapshot(issues: Vec<Value>) -> Snapshot {
    parse(
        &json!({
            "format": "nexus-flow linear snapshot",
            "version": 1,
            "exported_at": "2026-12-12T20:00:00Z",
            "workspace": "nocentraldb",
            "team": {"key": "NXS", "name": "nexus-flow"},
            "issues": issues
        })
        .to_string(),
    )
    .unwrap()
}

fn commit(sha: &str, title: &str) -> BaseCommit {
    BaseCommit {
        commit: sha.to_owned(),
        at: "2026-12-04T10:00:00Z".to_owned(),
        title: title.to_owned(),
    }
}

/// A base branch on GitHub with `commits`, newest first.
fn base(commits: Vec<BaseCommit>) -> Base {
    Base {
        branch: "main".to_owned(),
        origin: Some("https://github.com/nxsflow/nexus-flow".to_owned()),
        commits,
    }
}

fn planned(issues: Vec<Value>) -> Plan {
    plan(&snapshot(issues), "nx", &base(vec![]), &Held::default()).unwrap()
}

fn ticket<'a>(plan: &'a Plan, identifier: &str) -> &'a NewTicket {
    plan.tickets
        .iter()
        .find(|t| t.identifier == identifier)
        .unwrap()
}

fn field(ticket: &NewTicket, name: &str) -> Option<Field> {
    ticket
        .fields
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, v)| v.clone())
}

fn text(value: &str) -> Option<Field> {
    Some(Field::Text(value.to_owned()))
}

fn links<'a>(plan: &'a Plan, identifier: &str) -> Option<&'a LinkChange> {
    plan.links.iter().find(|l| l.identifier == identifier)
}

fn works<'a>(plan: &'a Plan, identifier: &str) -> Vec<&'a NewWork> {
    plan.works
        .iter()
        .filter(|w| w.identifier == identifier)
        .collect()
}

#[test]
fn a_snapshot_of_another_format_or_version_is_refused() {
    let wrong = json!({"format": "something else", "version": 1}).to_string();
    assert!(parse(&wrong).is_err());
    let newer = json!({"format": "nexus-flow linear snapshot", "version": 2}).to_string();
    let error = parse(&newer).unwrap_err();
    assert!(error.message.contains('2'), "{}", error.message);
    assert!(parse("not json").is_err());
}

#[test]
fn a_ticket_keeps_its_linear_number_as_its_key_and_its_identifier() {
    let plan = planned(vec![issue(427, "backlog")]);

    let t = ticket(&plan, "NXS-427");
    assert_eq!(t.key, "nx.427");
    assert_eq!(field(t, "title"), text("Ticket 427"));
    assert_eq!(field(t, "description"), text("Why 427."));
    assert_eq!(t.by, "linear:Ada Example");
    assert_eq!(t.created_at, "2026-11-08T10:00:00.000Z");
    assert_eq!(t.updated_at, "2026-12-01T10:00:00.000Z");
    assert_eq!(
        t.first_note,
        "Imported from Linear as `NXS-427` (https://linear.app/nocentraldb/issue/NXS-427/slug)."
    );
}

#[test]
fn the_tickets_are_written_in_linear_number_order() {
    let plan = planned(vec![
        issue(3, "backlog"),
        issue(1, "backlog"),
        issue(2, "backlog"),
    ]);

    let keys: Vec<&str> = plan.tickets.iter().map(|t| t.key.as_str()).collect();
    assert_eq!(keys, ["nx.1", "nx.2", "nx.3"]);
}

#[test]
fn each_linear_state_maps_to_a_status_and_a_resolution() {
    let mut dup = issue(6, "duplicate");
    dup["relations"] = json!([{"type": "duplicate", "related": "NXS-5"}]);
    let plan = planned(vec![
        issue(1, "backlog"),
        issue(2, "unstarted"),
        issue(3, "started"),
        issue(4, "completed"),
        issue(5, "canceled"),
        dup,
    ]);

    let status = |id: &str| field(ticket(&plan, id), "status");
    let resolution = |id: &str| field(ticket(&plan, id), "resolution");
    assert_eq!(status("NXS-1"), text("open"));
    assert_eq!(status("NXS-2"), text("open"));
    assert_eq!(status("NXS-3"), text("in_progress"));
    assert_eq!(resolution("NXS-3"), None);
    assert_eq!(status("NXS-4"), text("closed"));
    assert_eq!(resolution("NXS-4"), text("done"));
    assert_eq!(
        field(ticket(&plan, "NXS-4"), "closedAt"),
        text("2026-12-02T10:00:00.000Z")
    );
    assert_eq!(resolution("NXS-5"), text("canceled"));
    assert_eq!(
        field(ticket(&plan, "NXS-5"), "closingComment"),
        text("Canceled in Linear.")
    );
    assert_eq!(
        field(ticket(&plan, "NXS-5"), "closedAt"),
        text("2026-12-03T10:00:00.000Z")
    );
    assert_eq!(resolution("NXS-6"), text("replaced"));
    assert_eq!(
        links(&plan, "NXS-6").unwrap().replaced_by.as_deref(),
        Some("NXS-5")
    );
}

#[test]
fn a_duplicate_without_its_target_is_canceled_and_reported() {
    let plan = planned(vec![issue(6, "duplicate")]);

    assert_eq!(
        field(ticket(&plan, "NXS-6"), "resolution"),
        text("canceled")
    );
    assert!(plan
        .report
        .reports
        .contains(&ImportEntry::DuplicateWithoutTarget {
            ticket: "NXS-6".to_owned(),
            key: "nx.6".to_owned()
        }));
}

#[test]
fn urgent_to_low_become_p0_to_p3_and_no_priority_stays_unset() {
    let issues = (0..=4)
        .map(|p| {
            let mut i = issue(p + 1, "backlog");
            i["priority"] = json!(p);
            i
        })
        .collect();
    let plan = planned(issues);

    let priority = |id: &str| field(ticket(&plan, id), "priority");
    assert_eq!(priority("NXS-1"), None);
    assert_eq!(priority("NXS-2"), Some(Field::Int(0)));
    assert_eq!(priority("NXS-3"), Some(Field::Int(1)));
    assert_eq!(priority("NXS-4"), Some(Field::Int(2)));
    assert_eq!(priority("NXS-5"), Some(Field::Int(3)));
}

#[test]
fn the_type_comes_from_children_and_labels() {
    let labelled = |n: u64, label: &str| {
        let mut i = issue(n, "backlog");
        i["labels"] = json!([label]);
        i
    };
    let mut child = issue(7, "backlog");
    child["parent"] = json!("NXS-1");
    let plan = planned(vec![
        labelled(1, "needs-owner"),
        labelled(2, "needs-owner"),
        labelled(3, "rfc"),
        labelled(4, "Bug"),
        labelled(5, "Feature"),
        labelled(6, "Research"),
        child,
    ]);

    let kind = |id: &str| field(ticket(&plan, id), "type");
    assert_eq!(
        kind("NXS-1"),
        text("epic"),
        "a ticket with children is an epic"
    );
    assert_eq!(kind("NXS-2"), text("question"));
    assert_eq!(kind("NXS-3"), text("decision"));
    assert_eq!(kind("NXS-4"), text("bug"));
    assert_eq!(kind("NXS-5"), text("feature"));
    assert_eq!(kind("NXS-6"), text("chore"));
    assert_eq!(kind("NXS-7"), text("chore"));
    assert_eq!(
        links(&plan, "NXS-7").unwrap().parent.as_deref(),
        Some("NXS-1")
    );
}

#[test]
fn labels_stay_verbatim_and_the_project_becomes_a_label() {
    let mut i = issue(1, "backlog");
    i["labels"] = json!(["needs-owner"]);
    i["project"] = json!("Move to the New Store");
    let plan = planned(vec![i]);

    assert_eq!(
        ticket(&plan, "NXS-1").labels,
        ["needs-owner", "move-to-the-new-store"]
    );
}

#[test]
fn an_owner_title_is_listed_with_its_type() {
    let mut i = issue(1, "backlog");
    i["title"] = json!("Owner: pick an option");
    i["labels"] = json!(["needs-owner"]);
    let plan = planned(vec![i]);

    assert!(plan.report.reports.contains(&ImportEntry::OwnerTitle {
        ticket: "NXS-1".to_owned(),
        key: "nx.1".to_owned(),
        kind: "question".to_owned()
    }));
}

#[test]
fn an_assignee_is_kept_as_text_and_reported() {
    let mut i = issue(1, "started");
    i["assignee"] = json!("Ada Example");
    let plan = planned(vec![i]);

    assert_eq!(
        field(ticket(&plan, "NXS-1"), "assignee"),
        text("Ada Example")
    );
    assert!(plan.report.reports.contains(&ImportEntry::AssigneeAsText {
        ticket: "NXS-1".to_owned(),
        key: "nx.1".to_owned(),
        assignee: "Ada Example".to_owned()
    }));
}

#[test]
fn a_due_date_is_carried() {
    let mut i = issue(1, "backlog");
    i["due_date"] = json!("2026-12-20");
    let plan = planned(vec![i]);

    assert_eq!(field(ticket(&plan, "NXS-1"), "due"), text("2026-12-20"));
}

#[test]
fn blocks_becomes_a_dependency_of_the_blocked_ticket_and_related_a_mention() {
    let mut a = issue(1, "backlog");
    a["relations"] = json!([
        {"type": "blocks", "related": "NXS-2"},
        {"type": "related", "related": "NXS-3"}
    ]);
    let plan = planned(vec![a, issue(2, "backlog"), issue(3, "backlog")]);

    assert_eq!(links(&plan, "NXS-2").unwrap().depends_on, ["NXS-1"]);
    assert_eq!(links(&plan, "NXS-1").unwrap().mentions, ["NXS-3"]);
    assert!(links(&plan, "NXS-3").is_none());
}

#[test]
fn identifiers_in_text_become_mentions_and_other_teams_stay_text() {
    let mut a = issue(1, "backlog");
    a["description"] = json!("See NXS-2, NEX-3 and NOC-4; NXS-1 is itself. NXS-99 is gone.");
    a["comments"] = json!([{
        "id": "c1", "parent": null, "author": "Ada Example",
        "created_at": "2026-11-05T10:00:00.000Z",
        "body": "Also https://linear.app/nocentraldb/issue/NXS-4/slug"
    }]);
    let plan = planned(vec![
        a,
        issue(2, "backlog"),
        issue(3, "backlog"),
        issue(4, "backlog"),
    ]);

    assert_eq!(
        links(&plan, "NXS-1").unwrap().mentions,
        ["NXS-2", "NXS-3", "NXS-4"]
    );
    let other = plan
        .report
        .not_carried
        .iter()
        .find(|n| n.what == "other_identifiers")
        .unwrap();
    assert_eq!(other.count, 1, "NOC-4");
    let urls = plan
        .report
        .not_carried
        .iter()
        .find(|n| n.what == "linear_urls")
        .unwrap();
    assert_eq!(urls.count, 1);
}

#[test]
fn a_relation_or_parent_outside_the_snapshot_is_reported() {
    let mut a = issue(1, "backlog");
    a["parent"] = json!("NXS-50");
    a["relations"] = json!([{"type": "blocks", "related": "MAN-2"}]);
    let plan = planned(vec![a]);

    assert!(links(&plan, "NXS-1").is_none());
    let outside: Vec<&ImportEntry> = plan
        .report
        .reports
        .iter()
        .filter(|e| matches!(e, ImportEntry::OutsideSnapshot { .. }))
        .collect();
    assert_eq!(outside.len(), 2);
}

#[test]
fn a_parent_that_has_a_parent_is_dropped() {
    let mut b = issue(2, "backlog");
    b["parent"] = json!("NXS-1");
    let mut c = issue(3, "backlog");
    c["parent"] = json!("NXS-2");
    let plan = planned(vec![issue(1, "backlog"), b, c]);

    assert_eq!(field(ticket(&plan, "NXS-2"), "type"), text("epic"));
    assert!(links(&plan, "NXS-2").is_none_or(|l| l.parent.is_none()));
    assert!(plan.report.reports.contains(&ImportEntry::ParentDropped {
        ticket: "NXS-2".to_owned(),
        key: "nx.2".to_owned(),
        parent: "NXS-1".to_owned()
    }));
    assert_eq!(
        links(&plan, "NXS-3").unwrap().parent.as_deref(),
        Some("NXS-2")
    );
}

#[test]
fn comments_become_notes_with_their_author_time_and_reply() {
    let mut a = issue(1, "backlog");
    a["comments"] = json!([
        {"id": "c2", "parent": "c1", "author": "Ada Example",
         "created_at": "2026-11-06T10:00:00.000Z", "body": "Answer."},
        {"id": "c1", "parent": null, "author": null,
         "created_at": "2026-11-05T10:00:00.000Z", "body": "Question?"}
    ]);
    let plan = planned(vec![a]);

    assert_eq!(plan.notes.len(), 2);
    assert_eq!(plan.notes[0].body, "Question?");
    assert_eq!(plan.notes[0].by, "linear:unknown");
    assert_eq!(plan.notes[0].reply_to, None);
    assert_eq!(plan.notes[1].body, "Answer.");
    assert_eq!(plan.notes[1].by, "linear:Ada Example");
    assert_eq!(plan.notes[1].created_at, "2026-11-06T10:00:00.000Z");
    assert_eq!(
        plan.notes[1].reply_to,
        Some((
            "2026-11-05T10:00:00.000Z".to_owned(),
            "Question?".to_owned()
        ))
    );
}

#[test]
fn a_done_ticket_gets_a_work_link_for_each_commit_that_names_it() {
    let commits = vec![
        commit("c3", "NXS-1: the rest (#30)"),
        commit("c2", "NEX-1: a slice (#20)"),
        commit("c1", "NXS-10: another ticket (#10)"),
    ];
    let plan = plan(
        &snapshot(vec![issue(1, "completed"), issue(10, "backlog")]),
        "nx",
        &base(commits),
        &Held::default(),
    )
    .unwrap();

    let links = works(&plan, "NXS-1");
    let urls: Vec<&str> = links.iter().map(|w| w.url.as_deref().unwrap()).collect();
    assert_eq!(
        urls,
        [
            "https://github.com/nxsflow/nexus-flow/pull/20",
            "https://github.com/nxsflow/nexus-flow/pull/30"
        ]
    );
    assert!(links.iter().all(|w| w.kind == WorkKind::Pr));
    assert_eq!(links[0].commit.as_deref(), Some("c2"));
    assert!(works(&plan, "NXS-10").is_empty(), "not done");
}

#[test]
fn a_done_ticket_no_commit_names_links_its_linear_issue_as_an_artifact() {
    let plan = planned(vec![issue(1, "completed")]);

    let links = works(&plan, "NXS-1");
    assert_eq!(links.len(), 1);
    assert_eq!(links[0].kind, WorkKind::Artifact);
    assert_eq!(
        links[0].url.as_deref(),
        Some("https://linear.app/nocentraldb/issue/NXS-1/slug")
    );
    assert!(plan
        .report
        .reports
        .contains(&ImportEntry::DoneWithoutCommit {
            ticket: "NXS-1".to_owned(),
            key: "nx.1".to_owned()
        }));
}

#[test]
fn a_ticket_an_earlier_import_wrote_is_not_written_again() {
    let mut a = issue(1, "completed");
    a["relations"] = json!([{"type": "related", "related": "NXS-2"}]);
    a["comments"] = json!([
        {"id": "c1", "parent": null, "author": "Ada Example",
         "created_at": "2026-11-05T10:00:00.000Z", "body": "Old."},
        {"id": "c2", "parent": null, "author": "Ada Example",
         "created_at": "2026-11-06T10:00:00.000Z", "body": "New."}
    ]);
    let mut held = Held::default();
    held.tickets.insert(
        "NXS-1".to_owned(),
        HeldTicket {
            key: "nx.1".to_owned(),
            mentions: ["NXS-2".to_owned()].into(),
            notes: [("2026-11-05T10:00:00.000Z".to_owned(), "Old.".to_owned())].into(),
            work: ["https://linear.app/nocentraldb/issue/NXS-1/slug".to_owned()].into(),
            ..HeldTicket::default()
        },
    );
    held.keys
        .insert("nx.1".to_owned(), Some("NXS-1".to_owned()));

    let plan = plan(
        &snapshot(vec![a, issue(2, "backlog")]),
        "nx",
        &base(vec![]),
        &held,
    )
    .unwrap();

    let created: Vec<&str> = plan.tickets.iter().map(|t| t.identifier.as_str()).collect();
    assert_eq!(created, ["NXS-2"]);
    assert!(links(&plan, "NXS-1").is_none(), "the mention is held");
    assert!(works(&plan, "NXS-1").is_empty(), "the artifact is held");
    let bodies: Vec<&str> = plan.notes.iter().map(|n| n.body.as_str()).collect();
    assert_eq!(bodies, ["New."]);
    assert_eq!(plan.report.counts.create, 1);
    assert_eq!(plan.report.counts.present, 1);
    assert!(plan.report.tickets[0].present);
}

#[test]
fn a_field_linear_changed_since_the_import_is_reported_and_kept() {
    let mut held = Held::default();
    held.tickets.insert(
        "NXS-1".to_owned(),
        HeldTicket {
            key: "nx.1".to_owned(),
            fields: [
                ("type".to_owned(), "chore".to_owned()),
                ("title".to_owned(), "Old title".to_owned()),
                ("status".to_owned(), "open".to_owned()),
            ]
            .into(),
            ..HeldTicket::default()
        },
    );
    held.keys
        .insert("nx.1".to_owned(), Some("NXS-1".to_owned()));

    let plan = plan(
        &snapshot(vec![issue(1, "started")]),
        "nx",
        &base(vec![]),
        &held,
    )
    .unwrap();

    assert!(plan.tickets.is_empty());
    assert!(plan.report.reports.contains(&ImportEntry::Diverged {
        ticket: "NXS-1".to_owned(),
        key: "nx.1".to_owned(),
        fields: vec!["status".to_owned(), "title".to_owned()]
    }));
}

#[test]
fn the_import_refuses_a_bad_tag_a_held_tag_and_a_taken_key() {
    let s = snapshot(vec![issue(1, "backlog")]);
    let refuse = |tag: &str, held: &Held| plan(&s, tag, &base(vec![]), held).unwrap_err();

    assert_eq!(refuse("NX", &Held::default()).code(), "not_a_tag");
    assert_eq!(refuse("n", &Held::default()).code(), "not_a_tag");
    assert_eq!(refuse("1x", &Held::default()).code(), "not_a_tag");
    let tag_held = Held {
        tag_held: true,
        ..Held::default()
    };
    assert_eq!(
        refuse("nx", &tag_held),
        PlanError::TagHeld {
            tag: "nx".to_owned()
        }
    );
    let mut taken = Held::default();
    taken.keys.insert("nx.1".to_owned(), None);
    assert_eq!(refuse("nx", &taken).code(), "key_taken");
    let mut other = Held::default();
    other.tickets.insert(
        "NXS-1".to_owned(),
        HeldTicket {
            key: "ab.1".to_owned(),
            ..HeldTicket::default()
        },
    );
    assert_eq!(
        refuse("nx", &other),
        PlanError::TagDiffers {
            identifier: "NXS-1".to_owned(),
            key: "ab.1".to_owned()
        }
    );
}

#[test]
fn the_report_counts_what_the_import_writes() {
    let mut a = issue(1, "completed");
    a["labels"] = json!(["rfc"]);
    a["priority"] = json!(2);
    a["relations"] = json!([{"type": "blocks", "related": "NXS-2"}]);
    a["comments"] = json!([{"id": "c1", "parent": null, "author": "Ada Example",
        "created_at": "2026-11-05T10:00:00.000Z", "body": "Note."}]);
    let plan = planned(vec![a, issue(2, "backlog")]);

    let counts = &plan.report.counts;
    assert_eq!(counts.create, 2);
    assert_eq!(counts.types["decision"], 1);
    assert_eq!(counts.types["chore"], 1);
    assert_eq!(counts.statuses["closed/done"], 1);
    assert_eq!(counts.statuses["open"], 1);
    assert_eq!(counts.linear_states["Done"], 1);
    assert_eq!(counts.priorities["P1"], 1);
    assert_eq!(counts.priorities["unset"], 1);
    assert_eq!(counts.labels["rfc"], 1);
    assert_eq!(counts.depends_on, 1);
    assert_eq!(counts.notes, 1);
    assert_eq!(counts.work["artifact"], 1);
    assert_eq!(plan.report.tag, "nx");
    assert_eq!(plan.report.snapshot.issues, 2);
    assert_eq!(plan.report.snapshot.team, "NXS");
    let authors = plan
        .report
        .not_carried
        .iter()
        .find(|n| n.what == "authors")
        .unwrap();
    assert_eq!(authors.count, 3, "two tickets and one comment");
    let merged = plan
        .report
        .not_carried
        .iter()
        .find(|n| n.what == "backlog_and_todo")
        .unwrap();
    assert_eq!(merged.count, 1);
}

#[test]
fn an_upload_is_reported() {
    let mut a = issue(1, "backlog");
    a["description"] = json!("![shot](https://uploads.linear.app/abc/def)");
    let plan = planned(vec![a]);

    assert!(plan.report.reports.contains(&ImportEntry::Upload {
        ticket: "NXS-1".to_owned(),
        key: "nx.1".to_owned()
    }));
}

/// NXS-682: a done ticket that only its old key names is linked from the commit that names it,
/// and that link is on main, so the ticket reads as on main (NXS-450) and the report does not
/// list it. Without GitHub the link is a branch link to the base branch, on main as well.
#[test]
fn a_done_ticket_only_its_old_key_names_is_linked_from_that_commit_and_not_reported() {
    let commits = vec![
        commit("c2", "NEX-1: the work (#20)"),
        commit("c1", "NXS-2: the work (#10)"),
    ];
    let issues = || snapshot(vec![issue(1, "completed"), issue(2, "completed")]);
    let on_github = plan(&issues(), "nx", &base(commits.clone()), &Held::default()).unwrap();
    let elsewhere = Base {
        origin: None,
        ..base(commits)
    };
    let off_github = plan(&issues(), "nx", &elsewhere, &Held::default()).unwrap();

    let pr = works(&on_github, "NXS-1");
    assert_eq!(pr.len(), 1);
    assert_eq!(pr[0].kind, WorkKind::Pr);
    assert_eq!(
        pr[0].url.as_deref(),
        Some("https://github.com/nxsflow/nexus-flow/pull/20")
    );
    assert_eq!(
        pr[0].commit.as_deref(),
        Some("c2"),
        "a commit on the base branch"
    );
    let branch = works(&off_github, "NXS-1");
    assert_eq!(branch.len(), 1);
    assert_eq!(branch[0].kind, WorkKind::Branch);
    assert_eq!(branch[0].branch.as_deref(), Some("main"), "the base branch");
    for plan in [&on_github, &off_github] {
        let report = serde_json::to_value(&plan.report.reports).unwrap();
        assert!(
            !report
                .as_array()
                .unwrap()
                .iter()
                .any(|e| e["ticket"] == "NXS-1"),
            "{report}"
        );
    }
}
