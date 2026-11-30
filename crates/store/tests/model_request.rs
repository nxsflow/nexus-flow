//! NXS-159: the request and its thread (RFC 0009, "The request", "The thread", "Request ids"), the
//! ticket's `request` reference (RFC 0009, "From a request to tickets"; RFC 0002, "The ticket"),
//! and a request as the target of a decision's subject and a status line elsewhere.

mod common;

use common::block_on;
use nexus_flow_store::model::{self, Module};
use nexus_flow_store::space_kind::{self, SpaceKind};
use nocentraldb::{Db, ObjectId, OpenOptions, Reference, Space, Value};

const REQUEST: &str = "requestsRequest";
const COMMENT: &str = "requestsComment";

fn open() -> (Db, Space) {
    let db = block_on(Db::open(OpenOptions::new(model::LOCK).in_memory())).unwrap();
    let space = block_on(db.spaces().create()).unwrap();
    (db, space)
}

fn create(space: &Space, collection: &str, fields: Vec<(&str, Value)>) -> ObjectId {
    block_on(space.create(collection, fields))
        .unwrap_or_else(|e| panic!("{collection} is a collection of the model: {e}"))
        .ids[0]
}

/// The ids of the first page of `index` of `collection` in `space`, its equality prefix fixed to
/// `equal`.
fn found(
    db: &Db,
    space: &Space,
    collection: &str,
    index: &str,
    equal: Vec<Value>,
) -> Vec<ObjectId> {
    let query = db
        .index(collection, index)
        .unwrap_or_else(|e| panic!("{collection}.{index} is declared: {e}"))
        .equal(equal);
    let page = block_on(space.find(query))
        .unwrap_or_else(|e| panic!("{collection}.{index} runs in one space: {e}"));
    page.items.iter().map(|object| object.id()).collect()
}

fn repository(space: &Space, name: &str) -> ObjectId {
    create(
        space,
        "requestsRepository",
        vec![("name", Value::from(name))],
    )
}

/// A request from `from` to `to` with `key`, `status` and `openedAt`.
fn request(
    space: &Space,
    key: &str,
    from: ObjectId,
    to: ObjectId,
    status: &str,
    opened_at: &str,
) -> ObjectId {
    create(
        space,
        REQUEST,
        vec![
            ("key", Value::from(key)),
            ("title", Value::from(format!("The request {key}"))),
            ("from", Value::from(from)),
            ("to", Value::from(to)),
            ("status", Value::from(status)),
            ("openedAt", Value::from(opened_at)),
        ],
    )
}

#[test]
fn a_request_is_written_with_every_field_of_the_rfc_and_read_back() {
    let (db, space) = open();
    let from = repository(&space, "nexflowit-app");
    let to = repository(&space, "central-infra");
    let goal = create(&space, "goalsGoal", vec![("key", Value::from("cb.1"))]);
    let id = create(
        &space,
        REQUEST,
        vec![
            ("key", Value::from("ka.7")),
            (
                "title",
                Value::from("A webhook endpoint for the billing provider"),
            ),
            ("body", Value::from("The provider **posts** events.")),
            ("from", Value::from(from)),
            ("to", Value::from(to)),
            ("status", Value::from("open")),
            ("goal", Value::from(goal)),
            ("openedBy", Value::from("9b2d")),
            ("openedAt", Value::from("2026-11-20T09:00:00Z")),
            ("statusAt", Value::from("2026-11-20T09:00:00Z")),
        ],
    );
    let read = block_on(space.get(REQUEST, id)).unwrap().unwrap();
    for (field, want) in [
        ("key", "ka.7"),
        ("title", "A webhook endpoint for the billing provider"),
        ("body", "The provider **posts** events."),
        ("status", "open"),
        ("openedBy", "9b2d"),
        ("openedAt", "2026-11-20T09:00:00Z"),
        ("statusAt", "2026-11-20T09:00:00Z"),
    ] {
        assert_eq!(read.get::<&str>(field).unwrap(), Some(want), "{field}");
    }
    for (field, want) in [("from", from), ("to", to), ("goal", goal)] {
        assert_eq!(read.get::<ObjectId>(field).unwrap(), Some(want), "{field}");
    }

    // A copy in a role session's ad-hoc space names the request it copies by `source`.
    let ad_hoc = block_on(db.spaces().create()).unwrap();
    let source = Reference::new(space.id(), id);
    let copy = create(
        &ad_hoc,
        REQUEST,
        vec![
            ("key", Value::from("ka.7")),
            ("status", Value::from("open")),
            ("source", Value::from(source)),
        ],
    );
    let read = block_on(ad_hoc.get(REQUEST, copy)).unwrap().unwrap();
    assert_eq!(read.get::<Reference>("source").unwrap(), Some(source));
}

/// RFC 0009, "Status": four statuses, and no other.
#[test]
fn a_request_takes_the_four_statuses_and_no_other() {
    let (_db, space) = open();
    for status in ["open", "accepted", "declined", "done"] {
        create(&space, REQUEST, vec![("status", Value::from(status))]);
    }
    let refused = block_on(space.create(REQUEST, vec![("status", Value::from("withdrawn"))]));
    assert!(refused.is_err(), "status `withdrawn` must be refused");
}

/// `byTo` gives a repository's incoming requests of one status oldest first, `byFrom` its
/// outgoing ones, `byGoal` a goal's requests of one status, and `byKey` the request of a key.
#[test]
fn requests_are_found_by_repository_status_goal_and_key() {
    let (db, space) = open();
    let app = repository(&space, "nexflowit-app");
    let infra = repository(&space, "central-infra");
    let later = request(&space, "ka.2", app, infra, "open", "2026-11-21T09:00:00Z");
    let first = request(&space, "ka.1", app, infra, "open", "2026-11-20T09:00:00Z");
    let accepted = request(
        &space,
        "ka.3",
        app,
        infra,
        "accepted",
        "2026-11-19T09:00:00Z",
    );
    let back = request(&space, "kb.1", infra, app, "open", "2026-11-18T09:00:00Z");

    let open = Value::from("open");
    assert_eq!(
        found(
            &db,
            &space,
            REQUEST,
            "byTo",
            vec![infra.into(), open.clone()]
        ),
        vec![first, later]
    );
    assert_eq!(
        found(
            &db,
            &space,
            REQUEST,
            "byTo",
            vec![infra.into(), "accepted".into()]
        ),
        vec![accepted]
    );
    assert_eq!(
        found(
            &db,
            &space,
            REQUEST,
            "byFrom",
            vec![app.into(), open.clone()]
        ),
        vec![first, later]
    );
    assert_eq!(
        found(
            &db,
            &space,
            REQUEST,
            "byFrom",
            vec![infra.into(), open.clone()]
        ),
        vec![back]
    );
    assert_eq!(
        found(&db, &space, REQUEST, "byKey", vec!["ka.3".into()]),
        vec![accepted]
    );

    let goal = create(&space, "goalsGoal", vec![("key", Value::from("cb.1"))]);
    block_on(space.update(REQUEST, later, vec![("goal", Value::from(goal))])).unwrap();
    assert_eq!(
        found(&db, &space, REQUEST, "byGoal", vec![goal.into(), open]),
        vec![later]
    );
}

#[test]
fn the_copy_of_a_request_is_found_by_its_source() {
    let (db, space) = open();
    let app = repository(&space, "nexflowit-app");
    let infra = repository(&space, "central-infra");
    let id = request(&space, "ka.1", app, infra, "open", "2026-11-20T09:00:00Z");
    let ad_hoc = block_on(db.spaces().create()).unwrap();
    let source = Reference::new(space.id(), id);
    let copy = create(&ad_hoc, REQUEST, vec![("source", Value::from(source))]);
    create(&ad_hoc, REQUEST, vec![("key", Value::from("ka.2"))]);

    assert_eq!(
        found(&db, &ad_hoc, REQUEST, "bySource", vec![source.into()]),
        vec![copy]
    );
}

#[test]
fn a_thread_entry_is_written_with_every_field_of_the_rfc_and_read_in_order() {
    let (db, space) = open();
    let app = repository(&space, "nexflowit-app");
    let infra = repository(&space, "central-infra");
    let id = request(&space, "ka.1", app, infra, "open", "2026-11-20T09:00:00Z");
    let other = request(&space, "ka.2", app, infra, "open", "2026-11-20T09:00:00Z");
    let entry = |kind: &str, at: &str, status: Option<&str>| {
        let mut fields = vec![
            ("request", Value::from(id)),
            ("kind", Value::from(kind)),
            ("body", Value::from(format!("Written at {at}"))),
            ("author", Value::from("9b2d")),
            ("at", Value::from(at)),
        ];
        if let Some(status) = status {
            fields.push(("status", Value::from(status)));
        }
        create(&space, COMMENT, fields)
    };
    let accepted = entry("status", "2026-11-21T09:00:00Z", Some("accepted"));
    let question = entry("comment", "2026-11-20T10:00:00Z", None);
    create(
        &space,
        COMMENT,
        vec![
            ("request", Value::from(other)),
            ("kind", Value::from("comment")),
        ],
    );

    let read = block_on(space.get(COMMENT, accepted)).unwrap().unwrap();
    assert_eq!(read.get::<ObjectId>("request").unwrap(), Some(id));
    for (field, want) in [
        ("kind", "status"),
        ("status", "accepted"),
        ("body", "Written at 2026-11-21T09:00:00Z"),
        ("author", "9b2d"),
        ("at", "2026-11-21T09:00:00Z"),
    ] {
        assert_eq!(read.get::<&str>(field).unwrap(), Some(want), "{field}");
    }
    assert_eq!(
        found(&db, &space, COMMENT, "byRequest", vec![id.into()]),
        vec![question, accepted]
    );
}

#[test]
fn a_thread_entry_takes_the_rfcs_kinds_and_statuses_and_no_other() {
    let (_db, space) = open();
    for kind in ["comment", "status"] {
        create(&space, COMMENT, vec![("kind", Value::from(kind))]);
    }
    for status in ["open", "accepted", "declined", "done"] {
        create(&space, COMMENT, vec![("status", Value::from(status))]);
    }
    for (field, value) in [("kind", "edit"), ("status", "withdrawn")] {
        let refused = block_on(space.create(COMMENT, vec![(field, Value::from(value))]));
        assert!(refused.is_err(), "{field} `{value}` must be refused");
    }
}

/// RFC 0009, "From a request to tickets": a ticket refers to the request it serves or waits for,
/// and `byRequest` finds a repository's tickets for one request.
#[test]
fn a_ticket_refers_to_a_request_and_is_found_by_it() {
    let (db, coordination) = open();
    let app = repository(&coordination, "nexflowit-app");
    let infra = repository(&coordination, "central-infra");
    let id = request(
        &coordination,
        "ka.1",
        app,
        infra,
        "open",
        "2026-11-20T09:00:00Z",
    );
    let other = request(
        &coordination,
        "ka.2",
        app,
        infra,
        "open",
        "2026-11-20T09:00:00Z",
    );
    let repository = block_on(db.spaces().create()).unwrap();
    let target = Reference::new(coordination.id(), id);
    let ticket = create(
        &repository,
        "ticketsTicket",
        vec![
            ("key", Value::from("ab.1")),
            ("request", Value::from(target)),
        ],
    );
    create(
        &repository,
        "ticketsTicket",
        vec![
            ("key", Value::from("ab.2")),
            (
                "request",
                Value::from(Reference::new(coordination.id(), other)),
            ),
        ],
    );
    create(
        &repository,
        "ticketsTicket",
        vec![("key", Value::from("ab.3"))],
    );

    let read = block_on(repository.get("ticketsTicket", ticket))
        .unwrap()
        .unwrap();
    assert_eq!(read.get::<Reference>("request").unwrap(), Some(target));
    assert_eq!(
        found(
            &db,
            &repository,
            "ticketsTicket",
            "byRequest",
            vec![target.into()]
        ),
        vec![ticket]
    );
}

/// RFC 0003, "decisionsSubject", and RFC 0007, "statusItem": a decision may be about a request,
/// and a status line may point at one, in the coordination space.
#[test]
fn a_decision_and_a_status_line_refer_to_a_request() {
    let (db, coordination) = open();
    let app = repository(&coordination, "nexflowit-app");
    let infra = repository(&coordination, "central-infra");
    let id = request(
        &coordination,
        "ka.1",
        app,
        infra,
        "open",
        "2026-11-20T09:00:00Z",
    );
    let target = Reference::new(coordination.id(), id);
    let repository = block_on(db.spaces().create()).unwrap();

    let decision = create(
        &repository,
        "decisionsDecision",
        vec![("handle", Value::from("2026-11-20-NEX-58-a-webhook"))],
    );
    let subject = create(
        &repository,
        "decisionsSubject",
        vec![
            ("decision", Value::from(decision)),
            ("elsewhere", Value::from(target)),
        ],
    );
    let note = create(
        &repository,
        "statusNote",
        vec![("date", Value::from("2026-11-20"))],
    );
    let line = create(
        &repository,
        "statusItem",
        vec![
            ("note", Value::from(note)),
            ("elsewhere", Value::from(target)),
        ],
    );

    for (collection, id) in [("decisionsSubject", subject), ("statusItem", line)] {
        let read = block_on(repository.get(collection, id)).unwrap().unwrap();
        assert_eq!(
            read.get::<Reference>("elsewhere").unwrap(),
            Some(target),
            "{collection}"
        );
    }
}

/// RFC 0009, "The coordination space" and "Members and roles": requests and their threads live in
/// the coordination space, and an ad-hoc space holds copies of requests, never a thread.
#[test]
fn requests_and_threads_belong_to_the_requests_module_and_their_kinds_of_space() {
    let kinds = |collection: &str| {
        space_kind::KINDS
            .iter()
            .find(|(name, _)| *name == collection)
            .map(|(_, kinds)| *kinds)
    };
    for collection in [REQUEST, COMMENT] {
        assert!(
            model::COLLECTIONS.contains(&(collection, Module::Requests)),
            "{collection}"
        );
    }
    assert_eq!(
        kinds(REQUEST),
        Some(&[SpaceKind::Coordination, SpaceKind::AdHoc][..])
    );
    assert_eq!(kinds(COMMENT), Some(&[SpaceKind::Coordination][..]));
}
