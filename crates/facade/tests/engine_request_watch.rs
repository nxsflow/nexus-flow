//! NXS-164: `Engine::request_watch`, the seam's counterpart of `nxs request watch` (RFC 0009,
//! "Learning of a request", "Public surfaces this RFC brings"): a stream of the events the command
//! prints, for the repository a caller passes. It starts with one `snapshot` event per request of
//! the repository that is `open` or `accepted`, then gives one event per change to a request or a
//! thread entry of the repository, or to the request a ticket of it links: `opened`, `status`,
//! `comment` or `link`, each with its origin, the request as `Engine::requests` gives it, and the
//! thread entry the change wrote.
//!
//! Local changes are written through the watching engine itself. Remote ones come from a second
//! device of the account, through NoCentralDB's in-process test relay (NXS-228), each device with a
//! data directory of its own.

mod common;

use std::fs;
use std::future::Future;
use std::path::PathBuf;
use std::pin::pin;
use std::sync::Arc;
use std::task::{Context, Poll, Wake, Waker};
use std::thread::{self, Thread};
use std::time::{Duration, Instant};

use common::{block_on, options, scratch};
use nexus_flow_facade::{
    init_with, set_relay, Engine, NewRequest, NewTicket, Origin, RequestChange, RequestEvent,
    RequestStatus, RequestTransition, RequestWatch,
};
use nexus_flow_store::testing::relay::Relay;

/// How long an event or a sync against the loopback relay may take before the test fails.
const WAIT: Duration = Duration::from_secs(30);

/// How long the test waits to be sure that no further event comes.
const QUIET: Duration = Duration::from_millis(500);

/// Two repositories of one group, run by the device of `first/`: `infra`, named
/// `central-infra`, which created the coordination space, and `app`, which joined it.
struct Group {
    base: PathBuf,
}

impl Group {
    fn new(test: &str) -> Group {
        let group = Group {
            base: scratch(test),
        };
        for folder in ["infra", "app"] {
            fs::create_dir_all(group.repo(folder)).unwrap();
            block_on(init_with(&group.repo(folder), group.options("first"))).unwrap();
        }
        let created = block_on(
            group
                .open("infra", "first")
                .coordination_create(Some("central-infra")),
        )
        .unwrap()
        .coordination;
        block_on(
            group
                .open("app", "first")
                .coordination_join(created, Some("app")),
        )
        .unwrap();
        group
    }

    fn options(&self, data: &str) -> nexus_flow_facade::Options {
        options(&self.base.join(data))
    }

    fn repo(&self, folder: &str) -> PathBuf {
        self.base.join(folder)
    }

    fn open(&self, folder: &str, data: &str) -> Engine {
        block_on(Engine::open_with(&self.repo(folder), self.options(data))).unwrap()
    }

    /// Joins a second device, `second/`, to the account through `infra`, and sets a test relay
    /// for both devices; the relay serves until it is dropped.
    fn second_device(&self) -> Relay {
        let first = self.options("first");
        let second = self.options("second");
        let infra = self.repo("infra");
        let requested = block_on(Engine::device_join_request_with(&infra, second.clone())).unwrap();
        let paired = block_on(
            self.open("infra", "first")
                .device_pair(&requested.invitation),
        )
        .unwrap();
        block_on(Engine::device_join_complete_with(
            &infra,
            second.clone(),
            &paired.answer,
        ))
        .unwrap();
        let relay = block_on(Relay::allowing(&first.data, first.keys.clone()));
        for setup in [&first, &second] {
            set_relay(setup, &relay.url().parse().unwrap()).unwrap();
        }
        relay
    }

    /// Opens `infra` on the device `data` and syncs it.
    fn synced(&self, data: &str) -> Engine {
        let mut engine = self.open("infra", data);
        block_on(engine.sync(Some(WAIT))).unwrap();
        engine
    }
}

impl Drop for Group {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

fn new(to: &str, title: &str) -> NewRequest {
    NewRequest {
        to: to.to_owned(),
        title: title.to_owned(),
        body: None,
        goal: None,
    }
}

fn ticket(title: &str) -> NewTicket {
    NewTicket {
        kind: "feature".to_owned(),
        title: title.to_owned(),
        description: "Why it exists".to_owned(),
        ..NewTicket::default()
    }
}

/// The next event `watch` yields within `wait`, or `None` when none comes in time.
fn next_within(watch: &mut RequestWatch<'_>, wait: Duration) -> Option<RequestEvent> {
    struct Unpark(Thread);
    impl Wake for Unpark {
        fn wake(self: Arc<Self>) {
            self.0.unpark();
        }
    }
    let waker = Waker::from(Arc::new(Unpark(thread::current())));
    let mut context = Context::from_waker(&waker);
    let mut next = pin!(watch.next());
    let until = Instant::now() + wait;
    loop {
        match next.as_mut().poll(&mut context) {
            Poll::Ready(event) => {
                return Some(event.expect("the watch ended").expect("the watch failed"))
            }
            Poll::Pending => {
                let now = Instant::now();
                if now >= until {
                    return None;
                }
                thread::park_timeout(until - now);
            }
        }
    }
}

/// The events `watch` yields until none comes within `QUIET`.
fn drain(watch: &mut RequestWatch<'_>) -> Vec<RequestEvent> {
    let mut events = Vec::new();
    while let Some(event) = next_within(watch, QUIET) {
        events.push(event);
    }
    events
}

#[test]
fn the_watch_starts_with_the_repositorys_open_and_accepted_requests() {
    let group = Group::new("engine-request-watch-snapshot");
    let infra = group.open("infra", "first");
    let own = block_on(infra.repository()).unwrap();
    let app = group.open("app", "first");
    let asking = block_on(app.repository()).unwrap();
    let open = block_on(app.request_create(&asking, new("central-infra", "Open"))).unwrap();
    let accepted = block_on(app.request_create(&asking, new("central-infra", "Accepted")))
        .unwrap()
        .request
        .key;
    block_on(infra.request_transition(&own, &accepted, RequestTransition::Accept, None)).unwrap();
    let declined = block_on(app.request_create(&asking, new("central-infra", "Declined")))
        .unwrap()
        .request
        .key;
    block_on(infra.request_transition(
        &own,
        &declined,
        RequestTransition::Decline,
        Some("Not ours"),
    ))
    .unwrap();
    let outgoing = block_on(infra.request_create(&own, new("app", "Outgoing"))).unwrap();
    drop(app);

    let mut watch = block_on(infra.request_watch(&own)).unwrap();
    let events = drain(&mut watch);

    let listed = block_on(infra.requests(&own, &Default::default())).unwrap();
    assert_eq!(listed.len(), 3, "{listed:?}");
    let expected: Vec<RequestEvent> = listed
        .into_iter()
        .map(|request| RequestEvent {
            change: RequestChange::Snapshot,
            origin: Origin::Local,
            request,
            entry: None,
        })
        .collect();
    assert_eq!(events, expected);
    let titles: Vec<&str> = events.iter().map(|e| e.request.title.as_str()).collect();
    assert!(titles.contains(&open.request.title.as_str()), "{titles:?}");
    assert!(
        titles.contains(&outgoing.request.title.as_str()),
        "{titles:?}"
    );
    assert!(!titles.contains(&"Declined"), "{titles:?}");
}

#[test]
fn local_changes_give_opened_status_comment_and_link_events_with_origin_local() {
    let group = Group::new("engine-request-watch-local");
    let app = group.open("app", "first");
    let asking = block_on(app.repository()).unwrap();
    let incoming = block_on(app.request_create(&asking, new("central-infra", "Webhook")))
        .unwrap()
        .request
        .key;
    drop(app);
    let infra = group.open("infra", "first");
    let own = block_on(infra.repository()).unwrap();
    let work = block_on(infra.ticket_create(ticket("Build the webhook"))).unwrap();
    let mut watch = block_on(infra.request_watch(&own)).unwrap();
    let snapshot = drain(&mut watch);

    let opened = block_on(infra.request_create(&own, new("app", "A client"))).unwrap();
    let after_open = drain(&mut watch);
    let accepted =
        block_on(infra.request_transition(&own, &incoming, RequestTransition::Accept, None))
            .unwrap();
    let after_accept = drain(&mut watch);
    let commented = block_on(infra.request_comment(&own, &incoming, "Which events?")).unwrap();
    let after_comment = drain(&mut watch);
    block_on(infra.request_link(&own, &incoming, &work.id)).unwrap();
    let after_link = drain(&mut watch);
    block_on(infra.request_unlink(&work.id)).unwrap();
    let after_unlink = drain(&mut watch);
    block_on(infra.ticket_create(ticket("Unrelated"))).unwrap();
    let after_unrelated = drain(&mut watch);

    let shown = block_on(infra.request(&own, &incoming)).unwrap();
    assert_eq!(snapshot.len(), 1, "{snapshot:?}");
    assert_eq!(snapshot[0].change, RequestChange::Snapshot);
    assert_eq!(
        after_open,
        [RequestEvent {
            change: RequestChange::Opened,
            origin: Origin::Local,
            request: opened.request,
            entry: None,
        }]
    );
    assert_eq!(
        after_accept,
        [RequestEvent {
            change: RequestChange::Status,
            origin: Origin::Local,
            request: accepted.request.clone(),
            entry: accepted.thread.last().cloned(),
        }]
    );
    assert_eq!(after_accept[0].request.status, RequestStatus::Accepted);
    assert_eq!(
        after_comment,
        [RequestEvent {
            change: RequestChange::Comment,
            origin: Origin::Local,
            request: commented.request.clone(),
            entry: commented.thread.last().cloned(),
        }]
    );
    assert_eq!(
        after_comment[0].entry.as_ref().unwrap().body,
        "Which events?"
    );
    let link = RequestEvent {
        change: RequestChange::Link,
        origin: Origin::Local,
        request: shown.request,
        entry: None,
    };
    assert_eq!(after_link, std::slice::from_ref(&link));
    assert_eq!(after_unlink, [link]);
    assert_eq!(after_unrelated, []);
}

#[test]
fn a_request_that_arrived_while_offline_is_in_the_snapshot() {
    let group = Group::new("engine-request-watch-offline");
    let _relay = group.second_device();
    drop(group.synced("first"));
    let second = group.synced("second");
    let other = block_on(second.repository()).unwrap();
    let asked = block_on(second.request_create(&other, new("app", "While you were away")))
        .unwrap()
        .request;
    let mut second = second;
    block_on(second.sync(Some(WAIT))).unwrap();
    drop(second);

    let infra = group.synced("first");
    let own = block_on(infra.repository()).unwrap();
    let mut watch = block_on(infra.request_watch(&own)).unwrap();
    let events = drain(&mut watch);

    let titles: Vec<(&RequestChange, &str)> = events
        .iter()
        .map(|e| (&e.change, e.request.title.as_str()))
        .collect();
    assert_eq!(titles, [(&RequestChange::Snapshot, asked.title.as_str())]);
    assert_eq!(events[0].request.id, asked.id);
}

#[test]
fn a_change_another_device_wrote_comes_with_origin_remote() {
    let group = Group::new("engine-request-watch-remote");
    let _relay = group.second_device();
    let infra = group.synced("first");
    let own = block_on(infra.repository()).unwrap();
    let mut second = group.synced("second");
    let mut watch = block_on(infra.request_watch(&own)).unwrap();
    assert_eq!(drain(&mut watch), []);

    let other = block_on(second.repository()).unwrap();
    let asked = block_on(second.request_create(&other, new("app", "From the other device")))
        .unwrap()
        .request;
    block_on(second.sync(Some(WAIT))).unwrap();

    let event = next_within(&mut watch, WAIT).expect("the remote change arrives");
    assert_eq!(event.change, RequestChange::Opened);
    assert_eq!(event.origin, Origin::Remote);
    assert_eq!(event.request.id, asked.id);
    assert_eq!(event.entry, None);
}
