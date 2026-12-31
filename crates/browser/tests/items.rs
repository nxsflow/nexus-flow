//! What each ticket of `tickets()` carries (NXS-526), tested natively: the fields manufakt.io's
//! board shows, read-only and in camelCase, taken from the seam's ticket. Its holder and the
//! author of each note appear by name (a member's tag, or the text v1 kept), with their role,
//! never by a member id or an account fingerprint; `deps` and `dependents` name each edge's kind.

use nexus_flow_browser::board;
use nexus_flow_facade::{Derived, Edge, Holder, Member, MemberKind, Note, Ticket};
use serde_json::{json, Value};

const CODER: &str = "1111111111111111111111111111111111111111111111111111111111111111";
const GONE: &str = "2222222222222222222222222222222222222222222222222222222222222222";
const FINGERPRINT: &str = "12345-12345-12345-12345-12345-12345-12345-12345-12345-12345-12345-12345";

fn ticket(key: &str, kind: &str) -> Ticket {
    Ticket {
        id: format!("{key}-id"),
        key: key.to_owned(),
        kind: kind.to_owned(),
        title: format!("{key} title"),
        status: "open".to_owned(),
        resolution: None,
        priority: None,
        assignee: None,
        parent: None,
        labels: Vec::new(),
        due: None,
        defer_until: None,
        created_at: None,
        updated_at: None,
        closed_at: None,
        archived_at: None,
        request: None,
        derived: Derived::default(),
        description: String::new(),
        design: String::new(),
        completion_criterion: String::new(),
        closing_comment: None,
        replaced_by: None,
        replaces: Vec::new(),
        deps: Vec::new(),
        dependents: Vec::new(),
        children: Vec::new(),
        contributes_to: Vec::new(),
        mentions: Vec::new(),
        mentioned_by: Vec::new(),
        notes: Vec::new(),
        work: Vec::new(),
        references: Vec::new(),
    }
}

fn members() -> Vec<Member> {
    vec![Member {
        member: CODER.to_owned(),
        kind: MemberKind::SubAgent,
        role: Some("coder".to_owned()),
        ticket: None,
        parent: None,
        tag: Some("ka".to_owned()),
        tag_shared: false,
        account: FINGERPRINT.to_owned(),
        account_identity: None,
    }]
}

fn edge(key: &str) -> Edge {
    Edge {
        key: key.to_owned(),
        status: "open".to_owned(),
        done: Some(false),
        on_main: None,
    }
}

fn holder(kind: &str, id: &str, role: Option<&str>) -> Option<Holder> {
    Some(Holder {
        kind: kind.to_owned(),
        id: id.to_owned(),
        role: role.map(str::to_owned),
    })
}

fn note(body: &str, by: Option<&str>) -> Note {
    Note {
        id: format!("{body}-id"),
        body: body.to_owned(),
        reply_to: None,
        created_at: Some("2026-12-16T10:00:00.000000Z".to_owned()),
        created_by: by.map(str::to_owned),
    }
}

/// The unassigned items of the board of `tickets`, as JSON.
fn items(tickets: Vec<Ticket>) -> Vec<Value> {
    let shown = serde_json::to_value(board(tickets, &members())).unwrap();
    shown["unassigned"].as_array().unwrap().clone()
}

#[test]
fn an_item_carries_the_fields_the_board_shows() {
    let mut full = ticket("A-1", "feature");
    full.status = "closed".to_owned();
    full.resolution = Some("done".to_owned());
    full.description = "Why it exists".to_owned();
    full.design = "Two steps".to_owned();
    full.completion_criterion = "It works".to_owned();
    full.closing_comment = Some("Shipped".to_owned());
    full.labels = vec!["browser".to_owned(), "g3".to_owned()];
    full.priority = Some(1);
    full.assignee = holder("member", CODER, Some("coder"));
    full.due = Some("2026-12-20T00:00:00Z".to_owned());
    full.defer_until = Some("2026-12-17T00:00:00Z".to_owned());
    full.created_at = Some("2026-12-15T09:00:00Z".to_owned());
    full.updated_at = Some("2026-12-16T09:00:00Z".to_owned());
    full.closed_at = Some("2026-12-16T11:00:00Z".to_owned());
    full.deps = vec![edge("A-2")];
    full.contributes_to = vec!["A-3".to_owned()];
    full.dependents = vec![edge("A-4")];
    full.notes = vec![note("Started", Some(CODER))];

    assert_eq!(
        items(vec![full])[0],
        json!({
            "id": "A-1-id",
            "key": "A-1",
            "title": "A-1 title",
            "status": "closed",
            "resolution": "done",
            "state": "done",
            "rank": 0,
            "description": "Why it exists",
            "design": "Two steps",
            "completionCriterion": "It works",
            "closingComment": "Shipped",
            "labels": ["browser", "g3"],
            "priority": 1,
            "assignee": { "kind": "member", "name": "ka", "role": "coder", "memberKind": "subAgent" },
            "parent": null,
            "due": "2026-12-20T00:00:00Z",
            "deferUntil": "2026-12-17T00:00:00Z",
            "createdAt": "2026-12-15T09:00:00Z",
            "updatedAt": "2026-12-16T09:00:00Z",
            "closedAt": "2026-12-16T11:00:00Z",
            "deps": [
                { "key": "A-2", "kind": "dependsOn" },
                { "key": "A-3", "kind": "contributesTo" }
            ],
            "dependents": [{ "key": "A-4", "kind": "dependsOn" }],
            "goals": [],
            "notes": [{
                "author": { "kind": "member", "name": "ka", "role": "coder", "memberKind": "subAgent" },
                "createdAt": "2026-12-16T10:00:00.000000Z",
                "text": "Started"
            }]
        })
    );
}

#[test]
fn an_item_without_them_has_every_key_with_null_or_empty() {
    assert_eq!(
        items(vec![ticket("A-1", "chore")])[0],
        json!({
            "id": "A-1-id",
            "key": "A-1",
            "title": "A-1 title",
            "status": "open",
            "state": "open",
            "rank": 0,
            "description": "",
            "design": "",
            "completionCriterion": "",
            "closingComment": null,
            "labels": [],
            "priority": null,
            "assignee": null,
            "parent": null,
            "due": null,
            "deferUntil": null,
            "createdAt": null,
            "updatedAt": null,
            "closedAt": null,
            "deps": [],
            "dependents": [],
            "goals": [],
            "notes": []
        })
    );
}

#[test]
fn a_holder_appears_by_name_never_by_member_id_or_fingerprint() {
    let mut by_member = ticket("A-1", "feature");
    by_member.assignee = holder("member", CODER, Some("coder"));
    let mut by_gone = ticket("A-2", "feature");
    by_gone.assignee = holder("member", GONE, None);
    let mut by_owner = ticket("A-3", "feature");
    by_owner.assignee = holder("person", FINGERPRINT, Some("owner"));
    let mut by_text = ticket("A-4", "feature");
    by_text.assignee = holder("text", "carsten", None);
    by_text.notes = vec![
        note("By the coder", Some(CODER)),
        note("By one gone", Some(GONE)),
        note("Moved from v1", Some("carsten")),
        note("By nobody known", None),
    ];

    let shown = items(vec![by_member, by_gone, by_owner, by_text]);

    let assignees: Vec<&Value> = shown.iter().map(|i| &i["assignee"]).collect();
    assert_eq!(
        assignees,
        [
            &json!({ "kind": "member", "name": "ka", "role": "coder", "memberKind": "subAgent" }),
            &json!({ "kind": "member", "name": null, "role": null, "memberKind": null }),
            &json!({ "kind": "person", "name": null, "role": "owner", "memberKind": null }),
            &json!({ "kind": "text", "name": "carsten", "role": null, "memberKind": null }),
        ]
    );
    let authors: Vec<&Value> = shown[3]["notes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| &n["author"])
        .collect();
    assert_eq!(
        authors,
        [
            &json!({ "kind": "member", "name": "ka", "role": "coder", "memberKind": "subAgent" }),
            &json!({ "kind": "member", "name": null, "role": null, "memberKind": null }),
            &json!({ "kind": "text", "name": "carsten", "role": null, "memberKind": null }),
            &Value::Null,
        ]
    );
    let text = serde_json::to_string(&shown).unwrap();
    for secret in [CODER, GONE, FINGERPRINT] {
        assert!(!text.contains(secret), "{secret} in {text}");
    }
}

#[test]
fn a_ticket_another_contributes_to_lists_it_among_its_dependents() {
    let mut epic = ticket("A-1", "epic");
    epic.dependents = vec![edge("A-3")];
    let mut target = ticket("A-2", "feature");
    target.dependents = vec![edge("A-3")];
    let mut contributor = ticket("A-3", "feature");
    contributor.deps = vec![edge("A-2")];
    contributor.contributes_to = vec!["A-2".to_owned(), "A-1".to_owned()];
    let mut other = ticket("A-4", "chore");
    other.contributes_to = vec!["A-2".to_owned()];

    let shown = items(vec![epic, target, contributor, other]);

    assert_eq!(
        shown[0]["dependents"],
        json!([
            { "key": "A-3", "kind": "dependsOn" },
            { "key": "A-3", "kind": "contributesTo" },
            { "key": "A-4", "kind": "contributesTo" }
        ]),
        "the dependsOn edges as the seam lists them, then the contributesTo edges in the order of \
         the listed tickets"
    );
}
