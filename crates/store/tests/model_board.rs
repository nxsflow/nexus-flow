//! The board's model (RFC 0014, "The entry", "The reply", "Where the board lives", "The ticket
//! link", "A goal's target date"): `boardEntry` and `boardReply` in the coordination space with
//! their fields and indexes, the account's default coordination as one `coordinationDefault`
//! record, `ticketLink` on `requestsRepository` and `targetDate` on `goalsGoal`.

mod common;

use common::block_on;
use nexus_flow_store::model::{self, Module};
use nexus_flow_store::space_kind::{self, SpaceKind};
use nocentraldb::{Db, ObjectId, OpenOptions, Reference, Space, Value};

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

fn found(db: &Db, space: &Space, collection: &str, index: &str, equal: Vec<Value>) -> Vec<String> {
    let query = db
        .index(collection, index)
        .unwrap_or_else(|e| panic!("{collection}.{index} is declared: {e}"))
        .equal(equal);
    let page = block_on(space.find(query)).unwrap();
    page.items
        .iter()
        .map(|o| o.get::<&str>("key").unwrap().unwrap_or_default().to_owned())
        .collect()
}

fn entry(space: &Space, key: &str, repository: ObjectId, state: &str, at: &str) -> ObjectId {
    create(
        space,
        "boardEntry",
        vec![
            ("key", Value::from(key)),
            ("kind", Value::from("ticket")),
            ("repository", Value::from(repository)),
            ("ticket", Value::from("NXS-651")),
            ("summary", Value::from("Answer the question")),
            ("priority", Value::from(1_i64)),
            ("state", Value::from(state)),
            ("createdAt", Value::from(at)),
            ("createdBy", Value::from("m1")),
        ],
    )
}

#[test]
fn an_entry_holds_every_field_of_the_rfc() {
    let (_db, space) = open();
    let repository = create(
        &space,
        "requestsRepository",
        vec![
            ("name", Value::from("app")),
            ("space", Value::from("0123456789abcdef0123456789abcdef")),
            (
                "ticketLink",
                Value::from("https://linear.app/acme/issue/{ticket}"),
            ),
        ],
    );
    let goal = create(&space, "goalsGoal", vec![("key", Value::from("ka.1"))]);
    let target = Reference::new(space.id(), goal);
    let mut fields = vec![
        ("key", Value::from("ka.2")),
        ("kind", Value::from("pr")),
        ("repository", Value::from(repository)),
        ("pr", Value::from(42_i64)),
        ("ticket", Value::from("ka.7")),
        ("ticketPriority", Value::from(2_i64)),
        ("goalRef", Value::from(target)),
        ("goalPosition", Value::from(1_i64)),
        ("goalSpace", Value::from("coordination")),
        ("priority", Value::from(1_i64)),
        ("state", Value::from("open")),
    ];
    for field in [
        "head",
        "firstHead",
        "goalKey",
        "goalTitle",
        "goalTargetDate",
        "url",
        "summary",
        "stateAt",
        "stateBy",
        "priorityBy",
        "chat",
        "createdAt",
        "createdBy",
    ] {
        fields.push((field, Value::from(field)));
    }
    let id = create(&space, "boardEntry", fields);

    let read = block_on(space.get("boardEntry", id)).unwrap().unwrap();
    assert_eq!(read.get::<i64>("pr").unwrap(), Some(42));
    assert_eq!(
        read.get::<ObjectId>("repository").unwrap(),
        Some(repository)
    );
    assert_eq!(read.get::<Reference>("goalRef").unwrap(), Some(target));
    assert_eq!(read.get::<&str>("goalSpace").unwrap(), Some("coordination"));
    assert_eq!(read.get::<&str>("chat").unwrap(), Some("chat"));
    let record = block_on(space.get("requestsRepository", repository))
        .unwrap()
        .unwrap();
    assert_eq!(
        record.get::<&str>("ticketLink").unwrap(),
        Some("https://linear.app/acme/issue/{ticket}")
    );
    let goal = block_on(space.update(
        "goalsGoal",
        goal,
        vec![("targetDate", Value::from("2027-01-03"))],
    ));
    assert!(goal.is_ok(), "goalsGoal has targetDate: {goal:?}");
}

#[test]
fn an_entry_takes_the_three_kinds_and_states_and_no_other() {
    let (_db, space) = open();
    for (field, value) in [
        ("kind", "card"),
        ("state", "held"),
        ("goalSpace", "factory"),
    ] {
        let refused = block_on(space.create("boardEntry", vec![(field, Value::from(value))]));
        assert!(refused.is_err(), "{field} = {value} is refused");
    }
}

#[test]
fn entries_are_found_by_key_state_ticket_and_repository() {
    let (db, space) = open();
    let app = create(
        &space,
        "requestsRepository",
        vec![("name", Value::from("app"))],
    );
    let infra = create(
        &space,
        "requestsRepository",
        vec![("name", Value::from("infra"))],
    );
    entry(&space, "ka.2", app, "open", "2026-12-28T10:00:02Z");
    entry(&space, "ka.1", app, "open", "2026-12-28T10:00:01Z");
    entry(&space, "ka.3", infra, "done", "2026-12-28T10:00:03Z");

    assert_eq!(
        found(&db, &space, "boardEntry", "byKey", vec!["ka.3".into()]),
        ["ka.3"]
    );
    assert_eq!(
        found(&db, &space, "boardEntry", "byState", vec!["open".into()]),
        ["ka.1", "ka.2"],
        "the open entries oldest first"
    );
    let mut by_ticket = found(
        &db,
        &space,
        "boardEntry",
        "byTicket",
        vec![Value::from(app), "NXS-651".into(), "open".into()],
    );
    by_ticket.sort();
    assert_eq!(
        by_ticket,
        ["ka.1", "ka.2"],
        "every field fixed: in object id order"
    );
    assert_eq!(
        found(
            &db,
            &space,
            "boardEntry",
            "byRepository",
            vec![Value::from(infra), "done".into()]
        ),
        ["ka.3"]
    );
}

#[test]
fn a_thread_is_read_in_order() {
    let (db, space) = open();
    let app = create(
        &space,
        "requestsRepository",
        vec![("name", Value::from("app"))],
    );
    let id = entry(&space, "ka.1", app, "open", "2026-12-28T10:00:00Z");
    for (key, at, kind, side) in [
        ("b", "2026-12-28T10:00:02.000000Z", "state", "pm"),
        ("a", "2026-12-28T10:00:01.000000Z", "reply", "person"),
    ] {
        create(
            &space,
            "boardReply",
            vec![
                ("entry", Value::from(id)),
                ("kind", Value::from(kind)),
                ("body", Value::from(key)),
                ("side", Value::from(side)),
                ("author", Value::from("m1")),
                ("at", Value::from(at)),
            ],
        );
    }
    let query = db
        .index("boardReply", "byEntry")
        .unwrap()
        .equal(vec![Value::from(id)]);
    let page = block_on(space.find(query)).unwrap();
    let bodies: Vec<&str> = page
        .items
        .iter()
        .map(|o| o.get::<&str>("body").unwrap().unwrap())
        .collect();
    assert_eq!(bodies, ["a", "b"]);
    let refused = block_on(space.create("boardReply", vec![("side", Value::from("owner"))]));
    assert!(refused.is_err(), "side is person or pm");
}

#[test]
fn the_default_coordination_is_one_record_found_by_its_creation() {
    let (db, space) = open();
    create(
        &space,
        "coordinationDefault",
        vec![
            ("author", Value::from("m1")),
            ("createdAt", Value::from("2026-12-28T10:00:00Z")),
        ],
    );
    let query = db.index("coordinationDefault", "byCreatedAt").unwrap();
    assert_eq!(block_on(space.find(query)).unwrap().items.len(), 1);
}

#[test]
fn the_board_belongs_to_its_modules_and_the_coordination_space() {
    for (name, module) in [
        ("boardEntry", Module::Board),
        ("boardReply", Module::Board),
        ("coordinationDefault", Module::Coordination),
    ] {
        assert!(model::COLLECTIONS.contains(&(name, module)), "{name}");
        let kinds = space_kind::KINDS
            .iter()
            .find(|(n, _)| *n == name)
            .unwrap()
            .1;
        assert_eq!(kinds, [SpaceKind::Coordination], "{name}");
    }
}
