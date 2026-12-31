//! NXS-651: watching the board (RFC 0014, "`nxs needs-owner watch`"). The watch starts with one
//! `snapshot` event per open entry, then gives one event per change, with its origin, the entry as
//! `list` gives it and the reply the change wrote: `posted`, `reply`, `state` and `priority`. With
//! `mine`, only the posting repository's entries.

mod common;

use std::future::Future;
use std::pin::pin;
use std::sync::Arc;
use std::task::{Context, Poll, Wake, Waker};
use std::thread::{self, Thread};
use std::time::{Duration, Instant};

use common::block_on;
use common::checkout::Checkout;
use nexus_flow_store::board::{
    self, BoardChange, BoardEvent, BoardPost, BoardWatch, EntryChange, EntryState, GoalChoice,
    ReplyKind,
};
use nexus_flow_store::opened::Opened;
use nexus_flow_store::requests::{self, Repository};
use nexus_flow_store::subscribe::Origin;

const QUIET: Duration = Duration::from_millis(300);

fn coordinated(test: &str) -> Checkout {
    let checkout = Checkout::new(test);
    block_on(requests::create(&mut checkout.opened(), Some("app"))).unwrap();
    checkout
}

fn own(opened: &Opened) -> Repository {
    block_on(requests::own_repository(opened)).unwrap()
}

fn post(opened: &Opened, summary: &str) -> String {
    block_on(board::post(
        opened,
        &own(opened),
        BoardPost {
            ticket: Some("NXS-651".to_owned()),
            summary: summary.to_owned(),
            goal: GoalChoice::NoGoal,
            ..BoardPost::default()
        },
    ))
    .unwrap()
    .entry
    .key
}

fn next_within(watch: &mut BoardWatch<'_>, wait: Duration) -> Option<BoardEvent> {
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

fn drain(watch: &mut BoardWatch<'_>) -> Vec<BoardEvent> {
    let mut events = Vec::new();
    while let Some(event) = next_within(watch, QUIET) {
        events.push(event);
    }
    events
}

fn changes(events: &[BoardEvent]) -> Vec<(EntryChange, String)> {
    events
        .iter()
        .map(|e| (e.change, e.entry.key.clone()))
        .collect()
}

#[test]
fn the_watch_starts_with_the_open_entries() {
    let checkout = coordinated("board-watch-snapshot");
    let opened = checkout.opened();
    let open = post(&opened, "Still open");
    let done = post(&opened, "Answered");
    block_on(board::change(
        &opened,
        Some(&own(&opened)),
        &done,
        BoardChange::Done { comment: None },
    ))
    .unwrap();
    let asked = post(&opened, "Asked back");
    block_on(board::reply(&opened, Some(&own(&opened)), &asked, "Which?")).unwrap();

    let mut watch = block_on(board::watch(&opened, Some(&own(&opened)), false)).unwrap();
    let events = drain(&mut watch);

    let mut keys: Vec<(EntryChange, String)> = changes(&events);
    keys.sort_by(|a, b| a.1.cmp(&b.1));
    let mut expected = vec![
        (EntryChange::Snapshot, open.clone()),
        (EntryChange::Snapshot, asked.clone()),
    ];
    expected.sort_by(|a, b| a.1.cmp(&b.1));
    assert_eq!(keys, expected);
    assert!(events
        .iter()
        .all(|e| e.origin == Origin::Local && e.reply.is_none()));
}

#[test]
fn local_changes_give_posted_reply_state_and_priority_events() {
    let checkout = coordinated("board-watch-local");
    let opened = checkout.opened();
    let mut watch = block_on(board::watch(&opened, Some(&own(&opened)), true)).unwrap();
    assert!(drain(&mut watch).is_empty());

    let key = post(&opened, "Decide");
    let after_post = drain(&mut watch);
    block_on(board::reply(&opened, Some(&own(&opened)), &key, "Which?")).unwrap();
    let after_reply = drain(&mut watch);
    block_on(board::change(
        &opened,
        Some(&own(&opened)),
        &key,
        BoardChange::Priority {
            priority: 0,
            reason: Some("Blocks G2".to_owned()),
        },
    ))
    .unwrap();
    let after_priority = drain(&mut watch);
    block_on(board::change(
        &opened,
        Some(&own(&opened)),
        &key,
        BoardChange::Done { comment: None },
    ))
    .unwrap();
    let after_done = drain(&mut watch);

    assert_eq!(changes(&after_post), [(EntryChange::Posted, key.clone())]);
    assert!(after_post[0].reply.is_none());
    assert_eq!(after_post[0].origin, Origin::Local);

    assert_eq!(changes(&after_reply), [(EntryChange::Reply, key.clone())]);
    let reply = after_reply[0].reply.as_ref().unwrap();
    assert_eq!(reply.kind, ReplyKind::Reply);
    assert_eq!(reply.body, "Which?");

    assert_eq!(
        changes(&after_priority),
        [(EntryChange::Priority, key.clone())]
    );
    assert_eq!(after_priority[0].entry.priority, 0);
    assert_eq!(
        after_priority[0].reply.as_ref().unwrap().body,
        "P0: Blocks G2"
    );

    assert_eq!(changes(&after_done), [(EntryChange::State, key.clone())]);
    assert_eq!(after_done[0].entry.state, EntryState::Done);
    assert_eq!(after_done[0].reply.as_ref().unwrap().kind, ReplyKind::State);
}

#[test]
fn the_change_names_print_as_the_rfc_names_them() {
    let names: Vec<&str> = [
        EntryChange::Snapshot,
        EntryChange::Posted,
        EntryChange::State,
        EntryChange::Priority,
        EntryChange::Reply,
    ]
    .iter()
    .map(|c| c.as_str())
    .collect();
    assert_eq!(names, ["snapshot", "posted", "state", "priority", "reply"]);
}
