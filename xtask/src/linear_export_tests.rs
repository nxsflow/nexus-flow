//! NXS-427: `cargo xtask linear-export` reads a Linear team read-only and writes one snapshot.
//! Every test here runs on canned GraphQL answers; none touches the network. The one live read
//! is `live_export_reads_the_nxs_team`, ignored by default.

use std::collections::VecDeque;

use serde_json::{json, Value};

use crate::linear_export::{export, CurlTransport, Snapshot, Transport, FORMAT, VERSION};

/// A transport that answers each request with the next canned body, and keeps the requests.
struct Canned {
    answers: VecDeque<String>,
    requests: Vec<Value>,
}

impl Canned {
    fn new(answers: Vec<Value>) -> Canned {
        Canned {
            answers: answers.into_iter().map(|a| a.to_string()).collect(),
            requests: Vec::new(),
        }
    }
}

impl Transport for Canned {
    fn post(&mut self, body: &str) -> anyhow::Result<String> {
        self.requests.push(serde_json::from_str(body).unwrap());
        Ok(self.answers.pop_front().expect("a canned answer"))
    }
}

fn team() -> Value {
    json!({"data": {"organization": {"urlKey": "nocentraldb"},
        "teams": {"nodes": [{"id": "team-1", "key": "NXS", "name": "nexus-flow"}]}}})
}

fn connection(nodes: Vec<Value>) -> Value {
    json!({"pageInfo": {"hasNextPage": false, "endCursor": null}, "nodes": nodes})
}

fn issue(number: u64) -> Value {
    json!({
        "id": format!("uuid-{number}"),
        "identifier": format!("NXS-{number}"),
        "number": number,
        "url": format!("https://linear.app/nocentraldb/issue/NXS-{number}/slug"),
        "title": format!("Ticket {number}"),
        "description": "Why.",
        "priority": 2,
        "state": {"name": "Done", "type": "completed"},
        "labels": connection(vec![json!({"name": "rfc"})]),
        "project": {"name": "Migrate to NoCentralDB"},
        "parent": null,
        "assignee": null,
        "creator": {"name": "Carsten Koch"},
        "createdAt": "2026-11-01T10:00:00.000Z",
        "updatedAt": "2026-11-02T10:00:00.000Z",
        "completedAt": "2026-11-02T10:00:00.000Z",
        "canceledAt": null,
        "dueDate": null,
        "relations": connection(vec![json!({"type": "blocks", "relatedIssue": {"identifier": "NXS-9"}})]),
        "comments": connection(vec![json!({
            "id": "c-1", "parent": null, "user": {"name": "Carsten Koch"}, "botActor": null,
            "createdAt": "2026-11-01T11:00:00.000Z", "body": "A note."
        })]),
    })
}

fn page(nodes: Vec<Value>, next: Option<&str>) -> Value {
    json!({"data": {"issues": {
        "pageInfo": {"hasNextPage": next.is_some(), "endCursor": next},
        "nodes": nodes
    }}})
}

#[test]
fn export_pages_through_the_team_and_writes_the_snapshot() {
    let mut canned = Canned::new(vec![
        team(),
        page(vec![issue(1)], Some("cursor-1")),
        page(vec![issue(2)], None),
    ]);

    let snapshot = export(&mut canned, "NXS", "2026-12-12T20:00:00Z").unwrap();

    assert_eq!(snapshot.format, FORMAT);
    assert_eq!(snapshot.version, VERSION);
    assert_eq!(snapshot.workspace, "nocentraldb");
    assert_eq!(snapshot.team.key, "NXS");
    assert_eq!(snapshot.exported_at, "2026-12-12T20:00:00Z");
    let ids: Vec<&str> = snapshot
        .issues
        .iter()
        .map(|i| i.identifier.as_str())
        .collect();
    assert_eq!(ids, ["NXS-1", "NXS-2"]);
    // The second page asks for the cursor the first one gave.
    assert_eq!(canned.requests[2]["variables"]["after"], "cursor-1");
    assert_eq!(canned.requests[1]["variables"]["team"], "NXS");
}

#[test]
fn an_issue_keeps_every_field_the_import_maps() {
    let mut canned = Canned::new(vec![team(), page(vec![issue(7)], None)]);

    let snapshot = export(&mut canned, "NXS", "now").unwrap();

    let written = serde_json::to_value(&snapshot.issues[0]).unwrap();
    assert_eq!(
        written,
        json!({
            "id": "uuid-7",
            "identifier": "NXS-7",
            "number": 7,
            "url": "https://linear.app/nocentraldb/issue/NXS-7/slug",
            "title": "Ticket 7",
            "description": "Why.",
            "priority": 2,
            "state": {"name": "Done", "type": "completed"},
            "labels": ["rfc"],
            "project": "Migrate to NoCentralDB",
            "parent": null,
            "assignee": null,
            "creator": "Carsten Koch",
            "created_at": "2026-11-01T10:00:00.000Z",
            "updated_at": "2026-11-02T10:00:00.000Z",
            "completed_at": "2026-11-02T10:00:00.000Z",
            "canceled_at": null,
            "due_date": null,
            "relations": [{"type": "blocks", "related": "NXS-9"}],
            "comments": [{
                "id": "c-1", "parent": null, "author": "Carsten Koch",
                "created_at": "2026-11-01T11:00:00.000Z", "body": "A note."
            }]
        })
    );
}

#[test]
fn a_bot_comment_names_the_bot() {
    let mut one = issue(3);
    one["comments"] = connection(vec![json!({
        "id": "c-9", "parent": {"id": "c-1"}, "user": null, "botActor": {"name": "GitHub"},
        "createdAt": "2026-11-01T11:00:00.000Z", "body": "Linked."
    })]);
    let mut canned = Canned::new(vec![team(), page(vec![one], None)]);

    let snapshot = export(&mut canned, "NXS", "now").unwrap();

    let comment = &snapshot.issues[0].comments[0];
    assert_eq!(comment.author.as_deref(), Some("GitHub"));
    assert_eq!(comment.parent.as_deref(), Some("c-1"));
}

#[test]
fn an_issue_with_more_comments_than_one_page_is_refused() {
    let mut one = issue(4);
    one["comments"]["pageInfo"]["hasNextPage"] = json!(true);
    let mut canned = Canned::new(vec![team(), page(vec![one], None)]);

    let error = export(&mut canned, "NXS", "now").unwrap_err().to_string();

    assert!(error.contains("NXS-4"), "{error}");
    assert!(error.contains("comments"), "{error}");
}

#[test]
fn a_graphql_error_is_reported() {
    let mut canned = Canned::new(vec![json!({"errors": [{"message": "Query too complex"}]})]);

    let error = export(&mut canned, "NXS", "now").unwrap_err().to_string();

    assert!(error.contains("Query too complex"), "{error}");
}

#[test]
fn an_unknown_team_is_refused() {
    let mut canned = Canned::new(vec![
        json!({"data": {"organization": {"urlKey": "nocentraldb"}, "teams": {"nodes": []}}}),
    ]);

    let error = export(&mut canned, "XYZ", "now").unwrap_err().to_string();

    assert!(error.contains("XYZ"), "{error}");
}

#[test]
fn every_request_is_a_query_never_a_mutation() {
    let mut canned = Canned::new(vec![team(), page(vec![issue(1)], None)]);

    export(&mut canned, "NXS", "now").unwrap();

    for request in &canned.requests {
        let query = request["query"].as_str().unwrap();
        assert!(!query.contains("mutation"), "{query}");
    }
}

#[test]
fn the_snapshot_reads_back() {
    let mut canned = Canned::new(vec![team(), page(vec![issue(1)], None)]);
    let snapshot = export(&mut canned, "NXS", "now").unwrap();

    let text = serde_json::to_string(&snapshot).unwrap();
    let read: Snapshot = serde_json::from_str(&text).unwrap();

    assert_eq!(read.issues.len(), 1);
}

/// The one live read: the NXS team through Linear's API, read-only. Run it where a key reaches
/// `api.linear.app` (the cloud proxy, or `LINEAR_API_KEY`):
/// `cargo test -p xtask live_export -- --ignored`.
#[test]
#[ignore = "reads Linear over the network"]
fn live_export_reads_the_nxs_team() {
    let snapshot = export(&mut CurlTransport::from_env(), "NXS", "now").unwrap();

    assert_eq!(snapshot.team.key, "NXS");
    assert!(!snapshot.issues.is_empty());
}
