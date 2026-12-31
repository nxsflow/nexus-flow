//! NXS-162: linking a ticket to a request and unlinking it (RFC 0009, "From a request to
//! tickets"). `link_request` sets the ticket's `request` reference, and its JSON's `request`
//! names the request with its key, its status and the relation: `serves` in the repository the
//! request is addressed to, `waits` in any other. When the request names a goal and the ticket
//! serves none, the same change writes the ticket's `serves` reference to it. `unlink_request`
//! clears the reference. A reader that cannot resolve the reference sees the request's id, and
//! `null` for what only the request can tell. Two repositories of one group share the device's
//! database: `central-infra`, which created the coordination space, and `app`, which joined it.

mod common;

use std::fs;
use std::path::PathBuf;

use common::{block_on, data_dir, keys, scratch};
use nexus_flow_store::data_dir::DataDir;
use nexus_flow_store::goals::{self, Goal, GoalPlace, NewGoal};
use nexus_flow_store::id::SpaceId;
use nexus_flow_store::opened::{self, Opened};
use nexus_flow_store::requests::{self, NewRequest, Repository, RequestDetail, RequestError};
use nexus_flow_store::tickets::keys::KeyError;
use nexus_flow_store::tickets::{self, NewReference, NewTicket, Ticket, TicketError};
use nocentraldb::{ObjectId, Reference, Value};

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

/// A request from `app` to `central-infra`, serving `goal` when one is given.
fn request(app: &Opened, own: &Repository, goal: Option<&Goal>) -> RequestDetail {
    let new = NewRequest {
        to: "central-infra".to_owned(),
        title: "Webhook".to_owned(),
        body: None,
        goal: goal.map(|g| g.key.clone()),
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

fn goal(opened: &Opened, title: &str) -> Goal {
    let new = NewGoal {
        coordination: true,
        consumer: Some("central-infra".to_owned()),
        title: title.to_owned(),
        focus: Some(GoalPlace::Last),
        ..NewGoal::default()
    };
    block_on(goals::add(opened, new)).unwrap()
}

fn show(opened: &Opened, key: &str) -> Ticket {
    block_on(tickets::show(opened, key)).unwrap()
}

#[test]
fn a_linked_ticket_waits_for_a_request_to_another_repository() {
    let group = Group::new("link-waits");
    let (app, own) = group.open("app");
    let asked = request(&app, &own, None);
    let waiting = ticket(&app, "Bill through the webhook");

    let linked = block_on(requests::link_request(
        &app,
        &own,
        &asked.request.key,
        &waiting.key,
    ))
    .unwrap();

    let named = linked
        .request
        .clone()
        .expect("the ticket names the request");
    assert_eq!(named.id, asked.request.id);
    assert_eq!(named.key.as_deref(), Some(asked.request.key.as_str()));
    assert_eq!(named.relation.as_deref(), Some("waits"));
    assert_eq!(named.status.as_deref(), Some("open"));
    assert_eq!(linked, show(&app, &waiting.key));
    let listed = block_on(tickets::list(&app, Default::default())).unwrap();
    assert_eq!(listed.items[0].request, Some(named));
}

#[test]
fn a_linked_ticket_serves_a_request_to_its_own_repository_and_follows_its_status() {
    let group = Group::new("link-serves");
    let (app, from_app) = group.open("app");
    let asked = request(&app, &from_app, None);
    drop(app);
    let (infra, own) = group.open("infra");
    let serving = ticket(&infra, "Run the webhook endpoint");

    block_on(requests::link_request(
        &infra,
        &own,
        &asked.request.id,
        &serving.id,
    ))
    .unwrap();
    block_on(requests::transition_request(
        &infra,
        &own,
        &asked.request.key,
        requests::RequestTransition::Accept,
        None,
    ))
    .unwrap();

    let named = show(&infra, &serving.key).request.unwrap();
    assert_eq!(named.relation.as_deref(), Some("serves"));
    assert_eq!(named.status.as_deref(), Some("accepted"));
    let shown = block_on(requests::show_request(&infra, &own, &asked.request.key)).unwrap();
    let listed = shown.tickets.unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].id, serving.id);
    assert_eq!(listed[0].relation, "serves");
}

#[test]
fn linking_to_a_request_with_a_goal_makes_a_ticket_that_serves_none_serve_it() {
    let group = Group::new("link-goal");
    let (app, own) = group.open("app");
    let first = goal(&app, "Win 20 paying customers");
    let second = goal(&app, "Ship the billing");
    let asked = request(&app, &own, Some(&first));
    let free = ticket(&app, "Serves nothing yet");
    let serving = ticket(&app, "Serves a goal already");
    block_on(tickets::reference(
        &app,
        &serving.key,
        NewReference {
            kind: "serves".to_owned(),
            target: second.key.clone(),
            ..NewReference::default()
        },
    ))
    .unwrap();

    let linked = block_on(requests::link_request(
        &app,
        &own,
        &asked.request.key,
        &free.key,
    ))
    .unwrap();
    let kept = block_on(requests::link_request(
        &app,
        &own,
        &asked.request.key,
        &serving.key,
    ))
    .unwrap();
    let again = block_on(requests::link_request(
        &app,
        &own,
        &asked.request.key,
        &free.key,
    ))
    .unwrap();

    let serves = |t: &Ticket| -> Vec<String> {
        t.references
            .iter()
            .filter(|r| r.kind == "serves")
            .map(|r| r.id.clone())
            .collect()
    };
    assert_eq!(serves(&linked), [first.id.as_str()]);
    let label = linked.references[0].label.clone().unwrap();
    assert_eq!(label, format!("{} Win 20 paying customers", first.key));
    assert_eq!(serves(&kept), [second.id.as_str()]);
    assert_eq!(serves(&again), [first.id.as_str()]);
    assert_eq!(again.request, linked.request);
}

#[test]
fn linking_again_replaces_the_request_and_unlinking_clears_it() {
    let group = Group::new("link-unlink");
    let (app, own) = group.open("app");
    let first = request(&app, &own, None);
    let second = request(&app, &own, None);
    let waiting = ticket(&app, "Bill through the webhook");
    block_on(requests::link_request(
        &app,
        &own,
        &first.request.key,
        &waiting.key,
    ))
    .unwrap();

    let moved = block_on(requests::link_request(
        &app,
        &own,
        &second.request.key,
        &waiting.key,
    ))
    .unwrap();
    let unlinked = block_on(requests::unlink_request(&app, &waiting.key)).unwrap();
    let again = block_on(requests::unlink_request(&app, &waiting.key)).unwrap_err();

    assert_eq!(moved.request.unwrap().id, second.request.id);
    assert_eq!(unlinked.request, None);
    assert_eq!(show(&app, &waiting.key).request, None);
    let shown = block_on(requests::show_request(&app, &own, &second.request.key)).unwrap();
    assert_eq!(shown.tickets, Some(Vec::new()));
    assert!(
        matches!(&again, RequestError::NotLinked { ticket } if *ticket == waiting.key),
        "{again:?}"
    );
}

#[test]
fn linking_an_unknown_request_or_ticket_is_refused_and_writes_nothing() {
    let group = Group::new("link-unknown");
    let (app, own) = group.open("app");
    let asked = request(&app, &own, None);
    let waiting = ticket(&app, "Bill through the webhook");

    let no_request =
        block_on(requests::link_request(&app, &own, "zz.99", &waiting.key)).unwrap_err();
    let no_ticket = block_on(requests::link_request(
        &app,
        &own,
        &asked.request.key,
        "zz.99",
    ))
    .unwrap_err();
    let unlink_none = block_on(requests::unlink_request(&app, "zz.99")).unwrap_err();

    assert!(
        matches!(&no_request, RequestError::RequestNotFound { request } if request == "zz.99"),
        "{no_request:?}"
    );
    for refused in [&no_ticket, &unlink_none] {
        assert!(
            matches!(
                refused,
                RequestError::Ticket(TicketError::Key(KeyError::KeyNotFound { key })) if key == "zz.99"
            ),
            "{refused:?}"
        );
    }
    assert_eq!(show(&app, &waiting.key).request, None);
}

#[test]
fn a_reader_that_cannot_resolve_the_request_sees_its_id_and_null_for_the_rest() {
    let group = Group::new("link-unresolved");
    let (app, own) = group.open("app");
    let waiting = ticket(&app, "Bill through the webhook");
    let space: SpaceId = own.space.parse().unwrap();
    let elsewhere: nocentraldb::SpaceId = "0123456789abcdef0123456789abcdef".parse().unwrap();
    let request: ObjectId = "fedcba9876543210fedcba9876543210".parse().unwrap();
    block_on(app.write(&space, |w| {
        w.update(
            "ticketsTicket",
            waiting.id.parse().unwrap(),
            [("request", Value::from(Reference::new(elsewhere, request)))],
        )
    }))
    .unwrap();

    let named = show(&app, &waiting.key).request.unwrap();

    assert_eq!(named.id, request.to_string());
    assert_eq!(named.key, None);
    assert_eq!(named.relation, None);
    assert_eq!(named.status, None);
}
