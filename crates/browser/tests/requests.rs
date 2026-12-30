//! NXS-676: the requests between repositories in the browser package (RFC 0009), tested natively:
//! `requests(spaceId, repository, filter?)`, `request(spaceId, repository, request)`, the four
//! decisions `requestAccept`, `requestDecline`, `requestDone` and `requestReopen`, and
//! `requestComment`. Each acts for the repository the page names by its record's name, as a
//! person's device, with `nxs request`'s rule and refusals. A request and a thread entry name
//! their author as the board does, by tag, role and the kind of member, never by a member id;
//! `transitions` says what the named repository may take now. A space that is no coordination
//! space has no requests; a write there is `not-found`. A refused write writes nothing.

use std::fs;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::pin;
use std::sync::Arc;
use std::task::{Context, Poll, Wake, Waker};
use std::thread::{self, Thread};

use nexus_flow_browser::{request_of, request_write, requests_of, RequestQuery, RequestWrite};
use nexus_flow_facade::{
    init_with, DataDir, DeviceKeys, Engine, Error, NewRequest, NewTicket, Options, RequestError,
    SpaceId, SpaceKind,
};
use nexus_flow_store::data_dir::Platform;
use serde_json::{json, Value};

/// Runs `future` to completion on this thread; a database without a relay needs no runtime.
fn block_on<F: Future>(future: F) -> F::Output {
    struct Unpark(Thread);
    impl Wake for Unpark {
        fn wake(self: Arc<Self>) {
            self.0.unpark();
        }
    }
    let waker = Waker::from(Arc::new(Unpark(thread::current())));
    let mut context = Context::from_waker(&waker);
    let mut future = pin!(future);
    loop {
        match future.as_mut().poll(&mut context) {
            Poll::Ready(output) => return output,
            Poll::Pending => thread::park(),
        }
    }
}

/// The engine's options for a data directory at `path`, with the keys in a file.
fn options(path: &Path) -> Options {
    let root = path.to_path_buf();
    let data = DataDir::resolve(Platform::Linux, move |name| {
        (name == "NXS_DATA_DIR").then(|| root.clone().into_os_string())
    })
    .unwrap();
    let keys = DeviceKeys::File(data.root().join("device.keys"));
    Options { data, keys }
}

/// Two repositories of one group, set up by one person's device: `infra`, named `central-infra`,
/// which created the coordination space, and `app`, which joined it.
struct Group {
    base: PathBuf,
}

impl Group {
    fn new(test: &str) -> Group {
        let base = std::env::temp_dir().join(format!("nxs-browser-{test}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();
        let group = Group {
            base: base.canonicalize().unwrap(),
        };
        for folder in ["infra", "app"] {
            fs::create_dir_all(group.base.join(folder)).unwrap();
            block_on(init_with(&group.base.join(folder), group.options())).unwrap();
        }
        let created = block_on(
            group
                .open("infra")
                .coordination_create(Some("central-infra")),
        )
        .unwrap()
        .coordination;
        block_on(group.open("app").coordination_join(created, Some("app"))).unwrap();
        group
    }

    fn options(&self) -> Options {
        options(&self.base.join("data"))
    }

    fn open(&self, folder: &str) -> Engine {
        block_on(Engine::open_with(&self.base.join(folder), self.options())).unwrap()
    }

    /// `app` asks `central-infra` for a webhook; returns the request's key.
    fn ask(&self) -> String {
        let app = self.open("app");
        let own = block_on(app.repository()).unwrap();
        let request = NewRequest {
            to: "central-infra".to_owned(),
            title: "Webhook".to_owned(),
            body: Some("Events: paid, refunded.\n".to_owned()),
            goal: None,
        };
        block_on(app.request_create(&own, request))
            .unwrap()
            .request
            .key
    }
}

impl Drop for Group {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

/// The engine's space of the kind `kind`.
fn space(engine: &Engine, kind: SpaceKind) -> SpaceId {
    block_on(engine.listed_spaces())
        .unwrap()
        .into_iter()
        .find(|s| s.kind == Some(kind))
        .unwrap()
        .space
}

/// The keys of the JSON object `value` serializes to, in the order they are written. It takes the
/// item itself: a `Value` keeps its keys sorted.
fn keys(value: &impl serde::Serialize) -> Vec<String> {
    let text = serde_json::to_string(value).unwrap();
    let object: serde_json::Map<String, Value> = serde_json::from_str(&text).unwrap();
    let mut keys: Vec<(usize, String)> = object
        .keys()
        .map(|k| (text.find(&format!("\"{k}\":")).unwrap(), k.clone()))
        .collect();
    keys.sort();
    keys.into_iter().map(|(_, k)| k).collect()
}

fn to_json(value: &impl serde::Serialize) -> Value {
    serde_json::to_value(value).unwrap()
}

/// The keys of `Request`, in the order of the package's interface.
const REQUEST: [&str; 14] = [
    "id",
    "key",
    "title",
    "from",
    "to",
    "direction",
    "status",
    "conflict",
    "goal",
    "openedBy",
    "openedAt",
    "statusAt",
    "comments",
    "transitions",
];

/// `RequestDetail` adds these to `Request`, in this order.
const DETAIL: [&str; 3] = ["body", "thread", "tickets"];

/// What a request's author is when the person's device that set the group up wrote it, but its
/// tag, which the device draws when it creates the space.
fn the_device() -> Value {
    json!({ "kind": "member", "name": null, "role": "owner", "memberKind": "device" })
}

/// `author` with its tag left out.
fn untagged(author: &Value) -> Value {
    let mut author = author.clone();
    author["name"] = Value::Null;
    author
}

#[test]
fn requests_lists_a_repository_s_requests_each_side_with_its_transitions() {
    let group = Group::new("requests-list");
    let key = group.ask();
    let mut engine = group.open("infra");
    let coordination = space(&engine, SpaceKind::Coordination);

    let incoming = block_on(requests_of(
        &mut engine,
        coordination,
        "central-infra",
        &RequestQuery::default(),
    ))
    .unwrap();
    let outgoing = block_on(requests_of(
        &mut engine,
        coordination,
        "app",
        &RequestQuery::default(),
    ))
    .unwrap();

    assert_eq!(incoming.len(), 1, "{}", to_json(&incoming));
    let request = to_json(&incoming[0]);
    assert_eq!(keys(&incoming[0]), REQUEST);
    assert_eq!(
        keys(&incoming[0].opened_by),
        ["kind", "name", "role", "memberKind"]
    );
    assert_eq!(request["key"], key.as_str());
    assert_eq!(request["title"], "Webhook");
    assert_eq!(request["from"]["name"], "app");
    assert_eq!(
        request["to"],
        json!({
            "name": "central-infra",
            "space": request["to"]["space"],
            "left": false,
            "ticketLink": null,
        })
    );
    assert_eq!(request["direction"], "incoming");
    assert_eq!(request["status"], "open");
    assert_eq!(request["goal"], Value::Null);
    assert_eq!(request["comments"], 0);
    assert_eq!(request["transitions"], json!(["accept", "decline"]));
    assert_eq!(untagged(&request["openedBy"]), the_device());
    assert!(
        request["openedBy"]["name"]
            .as_str()
            .is_some_and(|tag| tag.len() == 2),
        "{request}"
    );
    let asked = to_json(&outgoing[0]);
    assert_eq!(asked["direction"], "outgoing");
    assert_eq!(
        asked["transitions"],
        json!([]),
        "an open request has nothing to reopen"
    );
    let only_outgoing = RequestQuery {
        direction: Some("outgoing".to_owned()),
        ..RequestQuery::default()
    };
    let none = block_on(requests_of(
        &mut engine,
        coordination,
        "central-infra",
        &only_outgoing,
    ));
    assert_eq!(none.unwrap().len(), 0);
    let accepted = RequestQuery {
        status: vec!["accepted".to_owned()],
        ..RequestQuery::default()
    };
    let none = block_on(requests_of(
        &mut engine,
        coordination,
        "central-infra",
        &accepted,
    ));
    assert_eq!(none.unwrap().len(), 0);
}

#[test]
fn request_shows_the_body_thread_and_tickets_and_null_for_a_request_it_does_not_hold() {
    let group = Group::new("request-show");
    let key = group.ask();
    let mut engine = group.open("infra");
    let coordination = space(&engine, SpaceKind::Coordination);
    let repository = space(&engine, SpaceKind::Repository);

    let shown = block_on(request_of(&mut engine, coordination, "central-infra", &key))
        .unwrap()
        .unwrap();
    let missing = block_on(request_of(
        &mut engine,
        coordination,
        "central-infra",
        "zz.99",
    ));
    let elsewhere = block_on(request_of(&mut engine, repository, "central-infra", &key));

    let expected: Vec<&str> = REQUEST.iter().chain(DETAIL.iter()).copied().collect();
    assert_eq!(keys(&shown), expected);
    let shown = to_json(&shown);
    assert_eq!(shown["body"], "Events: paid, refunded.\n");
    assert_eq!(shown["thread"], json!([]));
    assert_eq!(shown["tickets"], json!([]));
    assert!(missing.unwrap().is_none());
    assert!(
        elsewhere.unwrap().is_none(),
        "a repository space holds no requests"
    );
}

#[test]
fn the_decisions_and_a_comment_write_as_nxs_request_does_for_the_side_they_act_for() {
    let group = Group::new("request-decide");
    let key = group.ask();
    let mut engine = group.open("infra");
    let coordination = space(&engine, SpaceKind::Coordination);
    let mut write = |repository: &str, write: RequestWrite| {
        block_on(request_write(
            &mut engine,
            coordination,
            repository,
            &key,
            write,
        ))
        .unwrap()
    };

    let accepted = write(
        "central-infra",
        RequestWrite::Accept {
            comment: Some("On it.".to_owned()),
        },
    );
    let done = write("central-infra", RequestWrite::Done { comment: None });
    let reopened = write(
        "app",
        RequestWrite::Reopen {
            reason: "Refunds are missing.".to_owned(),
        },
    );
    let commented = write(
        "app",
        RequestWrite::Comment {
            body: "Refunds since March.".to_owned(),
        },
    );
    let declined = write(
        "central-infra",
        RequestWrite::Decline {
            reason: "Refunds stay manual.".to_owned(),
        },
    );

    assert_eq!(
        keys(&accepted.thread[0]),
        ["id", "kind", "status", "body", "author", "at"]
    );
    let [accepted, done, reopened, commented, declined] =
        [accepted, done, reopened, commented, declined].map(|d| to_json(&d));
    assert_eq!(accepted["status"], "accepted");
    assert_eq!(accepted["transitions"], json!(["decline", "done"]));
    let entry = &accepted["thread"][0];
    assert_eq!(entry["kind"], "status");
    assert_eq!(entry["status"], "accepted");
    assert_eq!(entry["body"], "On it.");
    assert_eq!(entry["author"], accepted["openedBy"]);
    assert_eq!(done["status"], "done");
    assert_eq!(reopened["status"], "open");
    assert_eq!(
        reopened["transitions"],
        json!([]),
        "app is the requesting side"
    );
    assert_eq!(commented["comments"], 1);
    assert_eq!(commented["thread"][3]["kind"], "comment");
    assert_eq!(commented["thread"][3]["status"], Value::Null);
    assert_eq!(declined["status"], "declined");
    assert_eq!(declined["thread"].as_array().unwrap().len(), 5);
}

#[test]
fn a_refused_decision_rejects_with_its_kind_and_writes_nothing() {
    let group = Group::new("request-refused");
    let key = group.ask();
    let mut engine = group.open("infra");
    let coordination = space(&engine, SpaceKind::Coordination);
    let repository = space(&engine, SpaceKind::Repository);
    let mut refused = |space: SpaceId, repository: &str, request: &str, write: RequestWrite| {
        to_json(
            &block_on(request_write(
                &mut engine,
                space,
                repository,
                request,
                write,
            ))
            .unwrap_err(),
        )
    };

    let by_side = refused(
        coordination,
        "app",
        &key,
        RequestWrite::Accept { comment: None },
    );
    let no_row = refused(
        coordination,
        "central-infra",
        &key,
        RequestWrite::Done { comment: None },
    );
    let no_reason = refused(
        coordination,
        "central-infra",
        &key,
        RequestWrite::Decline {
            reason: " ".to_owned(),
        },
    );
    let no_body = refused(
        coordination,
        "app",
        &key,
        RequestWrite::Comment {
            body: String::new(),
        },
    );
    let unknown = refused(
        coordination,
        "central-infra",
        "zz.99",
        RequestWrite::Accept { comment: None },
    );
    let no_record = refused(
        coordination,
        "billing",
        &key,
        RequestWrite::Accept { comment: None },
    );
    let elsewhere = refused(
        repository,
        "central-infra",
        &key,
        RequestWrite::Accept { comment: None },
    );

    assert_eq!(
        by_side["kind"], "request-transition-not-allowed",
        "{by_side}"
    );
    assert_eq!(by_side["code"], "request_transition_not_allowed");
    assert_eq!(by_side["status"], "open");
    assert_eq!(by_side["transition"], "accept");
    assert_eq!(by_side["bySide"], true);
    assert_eq!(no_row["kind"], "request-transition-not-allowed");
    assert_eq!(no_row["transition"], "done");
    assert_eq!(no_row["bySide"], false);
    assert_eq!(no_reason["kind"], "invalid", "{no_reason}");
    assert_eq!(no_body["kind"], "invalid", "{no_body}");
    assert_eq!(unknown["kind"], "not-found", "{unknown}");
    assert_eq!(no_record["kind"], "invalid", "{no_record}");
    assert_eq!(elsewhere["kind"], "not-found", "{elsewhere}");
    for message in [&by_side, &no_reason, &no_record, &elsewhere] {
        let text = message["message"].as_str().unwrap();
        assert!(
            !text.contains("nxs") && !text.contains("nexus-flow.toml"),
            "{text}"
        );
    }
    let unchanged = block_on(request_of(&mut engine, coordination, "central-infra", &key))
        .unwrap()
        .unwrap();
    let unchanged = to_json(&unchanged);
    assert_eq!(unchanged["status"], "open");
    assert_eq!(unchanged["thread"], json!([]));
}

#[test]
fn a_space_that_is_no_coordination_space_has_no_requests() {
    let group = Group::new("requests-elsewhere");
    group.ask();
    let mut engine = group.open("infra");
    let repository = space(&engine, SpaceKind::Repository);

    let listed = block_on(requests_of(
        &mut engine,
        repository,
        "central-infra",
        &RequestQuery::default(),
    ));

    assert_eq!(listed.unwrap().len(), 0);
}

#[test]
fn a_filter_or_repository_the_package_does_not_know_is_invalid() {
    let group = Group::new("requests-invalid");
    let mut engine = group.open("infra");
    let coordination = space(&engine, SpaceKind::Coordination);
    let mut rejected = |repository: &str, query: RequestQuery| {
        to_json(&block_on(requests_of(&mut engine, coordination, repository, &query)).unwrap_err())
    };

    let direction = rejected(
        "central-infra",
        RequestQuery {
            direction: Some("sideways".to_owned()),
            ..RequestQuery::default()
        },
    );
    let status = rejected(
        "central-infra",
        RequestQuery {
            status: vec!["closed".to_owned()],
            ..RequestQuery::default()
        },
    );
    let repository = rejected("billing", RequestQuery::default());

    assert_eq!(direction["kind"], "invalid", "{direction}");
    assert_eq!(status["kind"], "invalid", "{status}");
    assert_eq!(repository["kind"], "invalid", "{repository}");
}

#[test]
fn a_request_s_tickets_are_those_of_the_repository_the_call_names() {
    let group = Group::new("request-tickets");
    let key = group.ask();
    let infra = group.open("infra");
    let own = block_on(infra.repository()).unwrap();
    let ticket = block_on(infra.ticket_create(NewTicket {
        kind: "feature".to_owned(),
        title: "Send the webhook".to_owned(),
        description: "For app's request".to_owned(),
        ..NewTicket::default()
    }))
    .unwrap();
    block_on(infra.request_link(&own, &key, &ticket.key)).unwrap();
    let mut engine = infra;
    let coordination = space(&engine, SpaceKind::Coordination);

    let asked = block_on(request_of(&mut engine, coordination, "central-infra", &key))
        .unwrap()
        .unwrap();
    let asking = block_on(request_of(&mut engine, coordination, "app", &key))
        .unwrap()
        .unwrap();

    let asked = to_json(&asked);
    assert_eq!(asked["tickets"].as_array().unwrap().len(), 1, "{asked}");
    assert_eq!(asked["tickets"][0]["title"], "Send the webhook");
    assert_eq!(asked["tickets"][0]["relation"], "serves");
    assert_eq!(asked["tickets"][0]["onMain"], Value::Null);
    assert_eq!(
        to_json(&asking)["tickets"],
        Value::Null,
        "the engine does not hold app's repository space, so it lists none of infra's for app"
    );
}

/// `group` with `folder`'s repository taken out of the coordination, as `nxs space
/// leave-coordination` does.
fn leave(group: &Group, folder: &str) {
    let mut engine = group.open(folder);
    block_on(engine.coordination_leave()).unwrap();
}

#[test]
fn a_repository_that_left_the_coordination_no_longer_changes_its_requests() {
    let group = Group::new("request-left-asked");
    let open = group.ask();
    let accepted = group.ask();
    let mut engine = group.open("app");
    let coordination = space(&engine, SpaceKind::Coordination);
    block_on(request_write(
        &mut engine,
        coordination,
        "central-infra",
        &accepted,
        RequestWrite::Accept { comment: None },
    ))
    .unwrap();
    drop(engine);
    leave(&group, "infra");
    let mut engine = group.open("app");
    let mut refused = |request: &str, write: RequestWrite| {
        to_json(
            &block_on(request_write(
                &mut engine,
                coordination,
                "central-infra",
                request,
                write,
            ))
            .unwrap_err(),
        )
    };

    let accept = refused(&open, RequestWrite::Accept { comment: None });
    let decline = refused(
        &open,
        RequestWrite::Decline {
            reason: "Out of scope.".to_owned(),
        },
    );
    let done = refused(&accepted, RequestWrite::Done { comment: None });
    let comment = refused(
        &open,
        RequestWrite::Comment {
            body: "Still here?".to_owned(),
        },
    );

    for (verb, refusal) in [
        ("accept", &accept),
        ("decline", &decline),
        ("done", &done),
        ("comment", &comment),
    ] {
        assert_eq!(refusal["kind"], "conflict", "{verb}: {refusal}");
    }
    let listed = block_on(requests_of(
        &mut engine,
        coordination,
        "central-infra",
        &RequestQuery::default(),
    ))
    .unwrap();
    assert_eq!(listed.len(), 2);
    for request in &listed {
        assert!(request.to.left, "{}", to_json(request));
        assert!(request.transitions.is_empty(), "{}", to_json(request));
    }
    let unchanged = to_json(
        &block_on(request_of(&mut engine, coordination, "app", &open))
            .unwrap()
            .unwrap(),
    );
    assert_eq!(unchanged["status"], "open");
    assert_eq!(unchanged["thread"], json!([]));
    let still_accepted = to_json(
        &block_on(request_of(&mut engine, coordination, "app", &accepted))
            .unwrap()
            .unwrap(),
    );
    assert_eq!(still_accepted["status"], "accepted");
}

#[test]
fn a_repository_that_left_the_coordination_no_longer_reopens_or_comments_on_what_it_asked() {
    let group = Group::new("request-left-asking");
    let key = group.ask();
    let mut engine = group.open("infra");
    let coordination = space(&engine, SpaceKind::Coordination);
    block_on(request_write(
        &mut engine,
        coordination,
        "central-infra",
        &key,
        RequestWrite::Decline {
            reason: "Out of scope.".to_owned(),
        },
    ))
    .unwrap();
    drop(engine);
    leave(&group, "app");
    let mut engine = group.open("infra");
    let mut refused = |write: RequestWrite| {
        to_json(
            &block_on(request_write(&mut engine, coordination, "app", &key, write)).unwrap_err(),
        )
    };

    let reopen = refused(RequestWrite::Reopen {
        reason: "Refunds are missing.".to_owned(),
    });
    let comment = refused(RequestWrite::Comment {
        body: "Please reconsider.".to_owned(),
    });

    assert_eq!(reopen["kind"], "conflict", "{reopen}");
    assert_eq!(comment["kind"], "conflict", "{comment}");
    let app = block_on(engine.repositories())
        .unwrap()
        .into_iter()
        .find(|r| r.name == "app")
        .unwrap();
    let asked_again = block_on(engine.request_create(
        &app,
        NewRequest {
            to: "central-infra".to_owned(),
            title: "More".to_owned(),
            body: None,
            goal: None,
        },
    ));
    assert!(
        matches!(
            asked_again,
            Err(Error::Request(RequestError::ActingRepositoryLeft { ref name })) if name == "app"
        ),
        "{asked_again:?}"
    );
    let shown = block_on(request_of(&mut engine, coordination, "app", &key))
        .unwrap()
        .unwrap();
    assert!(shown.request.transitions.is_empty(), "{}", to_json(&shown));
    assert_eq!(shown.request.status, "declined");
    assert_eq!(shown.thread.len(), 1, "only the decline");
    let other_side = block_on(request_of(&mut engine, coordination, "central-infra", &key))
        .unwrap()
        .unwrap();
    assert_eq!(
        other_side.request.transitions,
        Vec::<&str>::new(),
        "a declined request has nothing for the side asked"
    );
}
