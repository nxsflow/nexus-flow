//! `Engine::subscribe` (RFC 0001, "The library seam"; requirement R3): a stream of changes to the
//! local database, one `Change { space, origin }` per fold, bursts coalesced, for a view that
//! redraws. A local write gives one change with origin local; a write another member made, once
//! sync has brought it, gives one with origin remote. Neither waits on the network.
//!
//! The remote write goes through NoCentralDB's in-process test relay (NXS-228), between two
//! devices of one account, each with a data directory of its own.

mod common;

use std::fs;
use std::future::Future;
use std::path::Path;
use std::pin::pin;
use std::sync::Arc;
use std::task::{Context, Poll, Wake, Waker};
use std::thread::{self, Thread};
use std::time::{Duration, Instant};

use common::{block_on, options, scratch};
use nexus_flow_facade::{set_relay, Change, Engine, NewTicket, Origin, SpaceId, Subscription};
use nexus_flow_store::space::init;
use nexus_flow_store::testing::relay::Relay;

/// How long a change or a sync against the loopback relay may take before the test fails.
const WAIT: Duration = Duration::from_secs(30);

/// How long the test waits to be sure that no further change comes.
const QUIET: Duration = Duration::from_millis(500);

/// The next change `changes` yields within `wait`, or `None` when none comes in time.
fn next_within(changes: &mut Subscription, wait: Duration) -> Option<Change> {
    struct Unpark(Thread);
    impl Wake for Unpark {
        fn wake(self: Arc<Self>) {
            self.0.unpark();
        }
    }
    let waker = Waker::from(Arc::new(Unpark(thread::current())));
    let mut context = Context::from_waker(&waker);
    let mut next = pin!(changes.next());
    let until = Instant::now() + wait;
    loop {
        match next.as_mut().poll(&mut context) {
            Poll::Ready(change) => return Some(change.expect("the subscription ended")),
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

/// The repository space `nexus-flow.toml` in `repo` names.
fn space_of(repo: &Path) -> SpaceId {
    let text = fs::read_to_string(repo.join("nexus-flow.toml")).unwrap();
    let line = text.lines().find(|l| l.starts_with("repository")).unwrap();
    line.split('"').nth(1).unwrap().parse().unwrap()
}

fn ticket(title: &str) -> NewTicket {
    NewTicket {
        kind: "feature".to_owned(),
        title: title.to_owned(),
        description: "Why it exists".to_owned(),
        ..NewTicket::default()
    }
}

#[test]
fn a_local_write_produces_one_change_on_an_open_subscription() {
    let base = scratch("engine-subscribe-local");
    let repo = base.join("repo");
    let setup = options(&base.join("data"));
    block_on(init(&repo, &setup.data, setup.keys.clone())).unwrap();
    let engine = block_on(Engine::open_with(&repo, setup)).unwrap();
    let mut changes = engine.subscribe();

    block_on(engine.ticket_create(ticket("A local write"))).unwrap();

    assert_eq!(
        next_within(&mut changes, WAIT),
        Some(Change {
            space: space_of(&repo),
            origin: Origin::Local,
        })
    );
    assert_eq!(next_within(&mut changes, QUIET), None, "a second change");
    drop(engine);
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_synced_remote_write_produces_a_change_with_origin_remote() {
    let base = scratch("engine-subscribe-remote");
    let repo = base.join("repo");
    let first = options(&base.join("first"));
    let second = options(&base.join("second"));
    block_on(init(&repo, &first.data, first.keys.clone())).unwrap();
    let writer = block_on(Engine::open_with(&repo, first.clone())).unwrap();
    let requested = block_on(Engine::device_join_request_with(&repo, second.clone())).unwrap();
    let paired = block_on(writer.device_pair(&requested.invitation)).unwrap();
    block_on(Engine::device_join_complete_with(
        &repo,
        second.clone(),
        &paired.answer,
    ))
    .unwrap();
    drop(writer);
    let relay = block_on(Relay::allowing(&first.data, first.keys.clone()));
    for setup in [&first, &second] {
        set_relay(setup, &relay.url().parse().unwrap()).unwrap();
    }
    let mut writer = block_on(Engine::open_with(&repo, first)).unwrap();
    block_on(writer.sync(Some(WAIT))).unwrap();
    let mut reader = block_on(Engine::open_with(&repo, second)).unwrap();
    block_on(reader.sync(Some(WAIT))).unwrap();
    let mut changes = reader.subscribe();

    block_on(writer.ticket_create(ticket("A remote write"))).unwrap();
    block_on(writer.sync(Some(WAIT))).unwrap();
    block_on(reader.sync(Some(WAIT))).unwrap();

    let remote = Change {
        space: space_of(&repo),
        origin: Origin::Remote,
    };
    let until = Instant::now() + WAIT;
    let mut seen = Vec::new();
    while Instant::now() < until && !seen.contains(&remote) {
        match next_within(&mut changes, until - Instant::now()) {
            Some(change) => seen.push(change),
            None => break,
        }
    }
    assert!(seen.contains(&remote), "the changes seen: {seen:?}");
    drop((writer, reader));
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_burst_of_local_writes_produces_one_change() {
    let base = scratch("engine-subscribe-burst");
    let repo = base.join("repo");
    let setup = options(&base.join("data"));
    block_on(init(&repo, &setup.data, setup.keys.clone())).unwrap();
    let engine = block_on(Engine::open_with(&repo, setup)).unwrap();
    let mut changes = engine.subscribe();

    block_on(engine.ticket_create(ticket("The first write"))).unwrap();
    block_on(engine.ticket_create(ticket("The second write"))).unwrap();

    assert_eq!(
        next_within(&mut changes, WAIT),
        Some(Change {
            space: space_of(&repo),
            origin: Origin::Local,
        })
    );
    assert_eq!(next_within(&mut changes, QUIET), None, "a second change");
    drop(engine);
    fs::remove_dir_all(&base).unwrap();
}
