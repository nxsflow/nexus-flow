//! The browser package's shapes (NXS-398, slice (b)), tested natively: the board `tickets()`
//! answers (`{ projects: [{ ...the epic as an item, tickets }], unassigned }`, each ticket with its
//! `status` and `resolution` as `nxs ticket list --json` gives them and a `state` read from the
//! store's derived state; `items.rs` tests the other fields of a ticket), the relay URL with its
//! token, and the error kinds.

use nexus_flow_browser::{board, failure, relay_url, state};
use nexus_flow_facade::{CaughtUpError, Derived, Error, SpaceId, Ticket};
use serde_json::{json, Value};

fn ticket(key: &str, kind: &str, status: &str) -> Ticket {
    Ticket {
        id: format!("{key}-id"),
        key: key.to_owned(),
        kind: kind.to_owned(),
        title: format!("{key} title"),
        status: status.to_owned(),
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

fn open(key: &str, ready: Option<bool>, blocked: Option<bool>, deferred: Option<bool>) -> Ticket {
    let mut t = ticket(key, "feature", "open");
    t.derived.ready = ready;
    t.derived.blocked = blocked;
    t.derived.deferred = deferred;
    t
}

fn closed(key: &str, resolution: &str, on_main: Option<bool>) -> Ticket {
    let mut t = ticket(key, "feature", "closed");
    t.resolution = Some(resolution.to_owned());
    t.derived.done = Some(resolution == "done");
    t.derived.on_main = on_main;
    t
}

#[test]
fn the_state_reads_the_derived_state_the_store_computed() {
    let t = Some(true);
    let f = Some(false);
    assert_eq!(state(&open("A-1", t, f, f)), "ready");
    assert_eq!(state(&open("A-2", f, t, f)), "blocked");
    assert_eq!(state(&open("A-3", f, f, t)), "deferred");
    assert_eq!(
        state(&open("A-4", None, None, f)),
        "open",
        "readiness not known, as for a dependency done without a checkout"
    );
    assert_eq!(
        state(&ticket("A-5", "feature", "in_progress")),
        "in_progress"
    );
    assert_eq!(state(&closed("A-6", "done", None)), "done");
    assert_eq!(state(&closed("A-7", "done", Some(false))), "done");
    assert_eq!(state(&closed("A-8", "done", Some(true))), "on_main");
    assert_eq!(state(&closed("A-9", "canceled", None)), "canceled");
    assert_eq!(state(&closed("A-10", "replaced", None)), "replaced");
}

#[test]
fn the_board_groups_the_tickets_under_their_epics_and_keeps_the_rest_unassigned() {
    let epic = ticket("A-1", "epic", "open");
    let mut child = open("A-2", Some(true), Some(false), Some(false));
    child.parent = Some("A-1".to_owned());
    let lone = closed("A-3", "done", None);
    let mut orphan = ticket("A-4", "bug", "in_progress");
    orphan.parent = Some("A-99".to_owned());

    let shown = serde_json::to_value(board(vec![epic, child, lone, orphan], &[])).unwrap();

    assert_eq!(
        grouped(&shown),
        json!({
            "projects": [{
                "id": "A-1-id",
                "key": "A-1",
                "title": "A-1 title",
                "tickets": [
                    { "key": "A-2", "status": "open", "resolution": null, "state": "ready" }
                ]
            }],
            "unassigned": [
                { "key": "A-3", "status": "closed", "resolution": "done", "state": "done" },
                { "key": "A-4", "status": "in_progress", "resolution": null, "state": "in_progress" }
            ]
        }),
        "an epic is a project (RFC 0002: an epic is what Linear called a project); a ticket whose \
         epic is not listed is unassigned"
    );
}

/// The board `shown` with each item cut to its key, status, resolution and state; `items.rs`
/// tests the rest of an item.
fn grouped(shown: &Value) -> Value {
    let cut = |items: &Value| -> Value {
        items
            .as_array()
            .unwrap()
            .iter()
            .map(|i| {
                json!({
                    "key": i["key"],
                    "status": i["status"],
                    "resolution": i.get("resolution").cloned().unwrap_or(Value::Null),
                    "state": i["state"],
                })
            })
            .collect()
    };
    let mut grouped = shown.clone();
    for project in grouped["projects"].as_array_mut().unwrap() {
        *project = json!({
            "id": project["id"],
            "key": project["key"],
            "title": project["title"],
            "tickets": cut(&project["tickets"]),
        });
    }
    grouped["unassigned"] = cut(&shown["unassigned"]);
    grouped
}

/// NXS-651: a project is the epic's own ticket as an item shows it, with its tickets: its state,
/// rank in the same order as the other items, priority and assignee reach the page. The state
/// stays the epic's own, not one derived from its tickets.
#[test]
fn a_project_carries_the_epic_s_own_fields_as_an_item_does() {
    let mut epic = ticket("A-1", "epic", "in_progress");
    epic.priority = Some(1);
    let mut child = closed("A-3", "done", None);
    child.parent = Some("A-1".to_owned());
    let lone = open("A-2", Some(true), Some(false), Some(false));

    let shown = serde_json::to_value(board(vec![lone, epic, child], &[])).unwrap();

    let project = &shown["projects"][0];
    let item = &shown["unassigned"][0];
    let keys = |v: &Value| -> Vec<String> { v.as_object().unwrap().keys().cloned().collect() };
    let mut expected = keys(item);
    expected.push("tickets".to_owned());
    expected.sort();
    assert_eq!(
        keys(project),
        expected,
        "a project has every key an item has, and its tickets"
    );
    assert_eq!(project["key"], "A-1");
    assert_eq!(project["state"], "in_progress", "the epic's own state");
    assert_eq!(project["status"], "in_progress");
    assert_eq!(project["rank"], 1, "ranked among the items, epics included");
    assert_eq!(item["rank"], 0);
    assert_eq!(project["tickets"][0]["rank"], 2);
    assert_eq!(project["priority"], 1);
    assert_eq!(project["assignee"], Value::Null);
    assert_eq!(project["tickets"][0]["key"], "A-3");
}

#[test]
fn an_empty_space_is_an_empty_board() {
    let shown = serde_json::to_value(board(Vec::new(), &[])).unwrap();
    assert_eq!(shown, json!({ "projects": [], "unassigned": [] }));
}

#[test]
fn the_relay_url_carries_the_token_as_access_token() {
    assert_eq!(
        relay_url("wss://relay.example", "a.b-c_d~e"),
        "wss://relay.example?access_token=a.b-c_d~e"
    );
    assert_eq!(
        relay_url("wss://relay.example/?stage=x", "t+/=1 2"),
        "wss://relay.example/?stage=x&access_token=t%2B%2F%3D1%202"
    );
}

#[test]
fn errors_reject_with_a_kind_and_a_message() {
    let space: SpaceId = "00112233445566778899aabbccddeeff".parse().unwrap();
    let removed = failure(&Error::CaughtUp(CaughtUpError::Removed { space }));
    assert_eq!(removed.kind, "pairing-refused");
    assert!(removed.message.contains("00112233445566778899aabbccddeeff"));
    let relay = failure(&Error::CaughtUp(CaughtUpError::Relay {
        code: "connect_refused".to_owned(),
    }));
    assert_eq!(relay.kind, "relay");
    assert!(relay.message.contains("connect_refused"));
    let other = failure(&Error::Open(nexus_flow_facade::InitError::Database {
        message: "broken".to_owned(),
    }));
    assert_eq!(other.kind, "other");
    assert_eq!(
        serde_json::to_value(&other).unwrap(),
        json!({ "kind": "other", "message": other.message })
    );
}
