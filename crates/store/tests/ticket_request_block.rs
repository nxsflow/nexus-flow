//! NXS-163: a request blocks the tickets that wait for it (RFC 0009, "A request blocks the
//! tickets that wait for it"). A ticket whose `request` names a request addressed to another
//! repository is blocked, with the flag `waits_for_request`, while that request is anything but
//! `done`. A reader reads the status from the request, or from a copy with the same `source` in an
//! ad-hoc space it holds; a reader with neither sees the ticket blocked. A ticket that serves its
//! request is never blocked by it. Two repositories of one group share the device's database:
//! `central-infra`, which created the coordination space, and `app`, which joined it.

mod common;

use std::fs;
use std::path::PathBuf;

use common::{block_on, data_dir, keys, scratch};
use nexus_flow_store::data_dir::DataDir;
use nexus_flow_store::id::SpaceId;
use nexus_flow_store::opened::{self, Opened};
use nexus_flow_store::requests::{self, NewRequest, Repository, RequestDetail, RequestTransition};
use nexus_flow_store::space;
use nexus_flow_store::space_kind::SpaceKind;
use nexus_flow_store::tickets::{self, NewTicket, Ticket};
use nocentraldb::{ObjectId, Reference, Value};

const FLAG: &str = "waits_for_request";

/// A test's folder: the data directory, and the two repositories of the group beside it.
struct Group {
    base: PathBuf,
    data: DataDir,
}

impl Group {
    fn new(test: &str) -> Group {
        let base = scratch(test);
        let data = data_dir(&base.join("data"));
        for folder in ["infra", "app"] {
            let repo = base.join(folder);
            fs::create_dir_all(&repo).unwrap();
            block_on(nexus_flow_store::space::init(&repo, &data, keys(&data))).unwrap();
        }
        let mut infra =
            block_on(opened::repository(&base.join("infra"), &data, keys(&data))).unwrap();
        let created = block_on(requests::create(&mut infra, Some("central-infra"))).unwrap();
        drop(infra);
        let mut app = block_on(opened::repository(&base.join("app"), &data, keys(&data))).unwrap();
        block_on(requests::join(&mut app, created.coordination, Some("app"))).unwrap();
        Group { base, data }
    }

    /// The database opened in the checkout `folder`, and the repository it acts for.
    fn open(&self, folder: &str) -> (Opened, Repository) {
        let opened = block_on(opened::repository(
            &self.base.join(folder),
            &self.data,
            keys(&self.data),
        ))
        .unwrap();
        let own = block_on(requests::own_repository(&opened)).unwrap();
        (opened, own)
    }
}

impl Drop for Group {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

/// A request from `app` to `central-infra`.
fn request(app: &Opened, own: &Repository) -> RequestDetail {
    let new = NewRequest {
        to: "central-infra".to_owned(),
        title: "Webhook".to_owned(),
        body: None,
        goal: None,
    };
    block_on(requests::create_request(app, own, new)).unwrap()
}

fn ticket(opened: &Opened, title: &str) -> Ticket {
    let new = NewTicket {
        kind: "feature".to_owned(),
        title: title.to_owned(),
        description: "Why".to_owned(),
        ..NewTicket::default()
    };
    block_on(tickets::create(opened, new)).unwrap()
}

fn show(opened: &Opened, key: &str) -> Ticket {
    block_on(tickets::show(opened, key)).unwrap()
}

fn transition(opened: &Opened, own: &Repository, key: &str, to: RequestTransition) {
    block_on(requests::transition_request(opened, own, key, to, None)).unwrap();
}

/// `ready`, `blocked` and whether the ticket carries the flag, as `show` and `list` read it.
fn state(opened: &Opened, key: &str) -> (Option<bool>, Option<bool>, bool) {
    let shown = show(opened, key);
    let listed = block_on(tickets::list(opened, Default::default())).unwrap();
    let item = listed.items.iter().find(|t| t.key == key).unwrap();
    assert_eq!(
        item.derived.ready, shown.derived.ready,
        "list agrees with show"
    );
    assert_eq!(
        item.derived.flags, shown.derived.flags,
        "list agrees with show"
    );
    let flagged = shown.derived.flags.iter().any(|f| f == FLAG);
    (shown.derived.ready, shown.derived.blocked, flagged)
}

/// Points the ticket `ticket` of `app` at a request in a space the database does not hold, and
/// returns the reference.
fn unresolvable(app: &Opened, own: &Repository, ticket: &Ticket) -> Reference {
    let space: SpaceId = own.space.parse().unwrap();
    let elsewhere: nocentraldb::SpaceId = "0123456789abcdef0123456789abcdef".parse().unwrap();
    let request: ObjectId = "fedcba9876543210fedcba9876543210".parse().unwrap();
    let target = Reference::new(elsewhere, request);
    block_on(app.write(&space, |w| {
        w.update(
            "ticketsTicket",
            ticket.id.parse().unwrap(),
            [("request", Value::from(target))],
        )
    }))
    .unwrap();
    target
}

/// An ad-hoc space in the group's database holding a copy of the request `source`, with the
/// key `key` and the status `status`.
fn copy(group: &Group, source: Reference, key: &str, status: &str) {
    let data = &group.data;
    let ad_hoc = block_on(space::create(data, keys(data), SpaceKind::AdHoc)).unwrap();
    let opened = block_on(opened::space(ad_hoc, None, data, keys(data))).unwrap();
    block_on(opened.write(&ad_hoc, |w| {
        w.create(
            "requestsRequest",
            [
                ("key", Value::from(key)),
                ("title", Value::from("Webhook")),
                ("status", Value::from(status)),
                ("source", Value::from(source)),
            ],
        )
        .map(drop)
    }))
    .unwrap();
}

#[test]
fn a_waiting_ticket_is_blocked_until_its_request_is_done_then_ready() {
    let group = Group::new("block-waits");
    let (app, from_app) = group.open("app");
    let asked = request(&app, &from_app);
    let waiting = ticket(&app, "Bill through the webhook");
    block_on(requests::link_request(
        &app,
        &from_app,
        &asked.request.key,
        &waiting.key,
    ))
    .unwrap();
    assert_eq!(state(&app, &waiting.key), (Some(false), Some(true), true));
    drop(app);

    let (infra, own) = group.open("infra");
    transition(&infra, &own, &asked.request.key, RequestTransition::Accept);
    drop(infra);
    let (app, _) = group.open("app");
    assert_eq!(
        state(&app, &waiting.key),
        (Some(false), Some(true), true),
        "accepted is not done"
    );
    drop(app);

    let (infra, own) = group.open("infra");
    transition(&infra, &own, &asked.request.key, RequestTransition::Done);
    drop(infra);
    let (app, _) = group.open("app");
    assert_eq!(state(&app, &waiting.key), (Some(true), Some(false), false));
}

#[test]
fn a_serving_ticket_is_never_blocked_by_its_request() {
    let group = Group::new("block-serves");
    let (app, from_app) = group.open("app");
    let asked = request(&app, &from_app);
    drop(app);
    let (infra, own) = group.open("infra");
    let serving = ticket(&infra, "Run the webhook endpoint");
    block_on(requests::link_request(
        &infra,
        &own,
        &asked.request.key,
        &serving.key,
    ))
    .unwrap();

    assert_eq!(
        state(&infra, &serving.key),
        (Some(true), Some(false), false)
    );
    transition(&infra, &own, &asked.request.key, RequestTransition::Accept);
    assert_eq!(
        state(&infra, &serving.key),
        (Some(true), Some(false), false)
    );
}

#[test]
fn a_reader_with_neither_the_request_nor_a_copy_sees_the_ticket_blocked() {
    let group = Group::new("block-neither");
    let (app, own) = group.open("app");
    let waiting = ticket(&app, "Bill through the webhook");
    unresolvable(&app, &own, &waiting);

    assert_eq!(state(&app, &waiting.key), (Some(false), Some(true), true));
}

#[test]
fn a_reader_reads_the_status_from_a_copy_with_the_same_source() {
    let group = Group::new("block-copy");
    let (app, own) = group.open("app");
    let open = ticket(&app, "Waits for an open request");
    let source = unresolvable(&app, &own, &open);
    copy(&group, source, "ka.7", "accepted");
    drop(app);
    let (app, _) = group.open("app");

    let named = show(&app, &open.key).request.unwrap();
    assert_eq!(named.key.as_deref(), Some("ka.7"));
    assert_eq!(named.status.as_deref(), Some("accepted"));
    assert_eq!(state(&app, &open.key), (Some(false), Some(true), true));
}

#[test]
fn a_copy_that_reads_done_unblocks_the_ticket() {
    let group = Group::new("block-copy-done");
    let (app, own) = group.open("app");
    let waiting = ticket(&app, "Waits for a done request");
    let source = unresolvable(&app, &own, &waiting);
    copy(&group, source, "ka.7", "done");
    drop(app);
    let (app, _) = group.open("app");

    assert_eq!(
        show(&app, &waiting.key).request.unwrap().status.as_deref(),
        Some("done")
    );
    assert_eq!(state(&app, &waiting.key), (Some(true), Some(false), false));
}
