//! The order `tickets()` answers in (NXS-547), tested natively through the seam: the tickets of
//! a space in the order `nxs ticket list --sort rank` gives them, the `next` order (status,
//! claimed work first; the goal in focus; priority, an unset one after P4; type; due date; key).
//! Each project holds its tickets in that order, and so do the tickets of no epic, and each item
//! carries its `rank`, its position in that order across the whole space, 0 first.

use std::fs;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::pin;
use std::sync::Arc;
use std::task::{Context, Poll, Wake, Waker};
use std::thread::{self, Thread};

use nexus_flow_browser::read;
use nexus_flow_facade::{DataDir, DeviceKeys, Engine, NewTicket, Options, TicketClose};
use nexus_flow_store::data_dir::Platform;
use nexus_flow_store::space::init;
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

/// A fresh folder holding an empty `repo/`.
fn scratch(test: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("nxs-browser-{test}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("repo")).unwrap();
    dir.canonicalize().unwrap()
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

fn create(engine: &Engine, kind: &str, priority: Option<&str>, parent: Option<&str>) -> String {
    let new = NewTicket {
        kind: kind.to_owned(),
        title: "A ticket".to_owned(),
        description: "Why it exists".to_owned(),
        priority: priority.map(str::to_owned),
        parent: parent.map(str::to_owned),
        ..NewTicket::default()
    };
    block_on(engine.ticket_create(new)).unwrap().key
}

/// Each project's key with its tickets' keys and ranks, and the keys and ranks of the tickets
/// of no epic.
fn ranked(shown: &Value) -> Value {
    let cut = |items: &Value| -> Value {
        items
            .as_array()
            .unwrap()
            .iter()
            .map(|i| json!([i["key"], i["rank"]]))
            .collect()
    };
    json!({
        "projects": shown["projects"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| json!([p["key"], cut(&p["tickets"])]))
            .collect::<Vec<_>>(),
        "unassigned": cut(&shown["unassigned"]),
    })
}

#[test]
fn the_board_lists_in_the_next_order_and_ranks_each_ticket_across_the_space() {
    let base = scratch("order");
    let setup = options(&base.join("data"));
    block_on(init(&base.join("repo"), &setup.data, setup.keys.clone())).unwrap();
    let engine = block_on(Engine::open_with(&base.join("repo"), setup)).unwrap();

    // Created in key order, which is not the next order.
    let epic = create(&engine, "epic", Some("P2"), None);
    let p3 = create(&engine, "feature", Some("P3"), Some(&epic));
    let unset = create(&engine, "feature", None, Some(&epic));
    let p2_feature = create(&engine, "feature", Some("P2"), Some(&epic));
    let p2_bug = create(&engine, "bug", Some("P2"), Some(&epic));
    let claimed = create(&engine, "chore", Some("P4"), Some(&epic));
    let canceled = create(&engine, "feature", Some("P0"), None);
    let lone_p3 = create(&engine, "chore", Some("P3"), None);
    let lone_p1 = create(&engine, "feature", Some("P1"), None);
    block_on(engine.ticket_claim(&claimed, None)).unwrap();
    let close = TicketClose {
        reason: "Not needed".to_owned(),
        resolution: Some("canceled".to_owned()),
        ..TicketClose::default()
    };
    block_on(engine.ticket_close(&canceled, close)).unwrap();

    let shown = serde_json::to_value(block_on(read(&engine)).unwrap()).unwrap();

    // The next order across the space: the claimed chore (in progress); then the open ones by
    // priority, P1, the P2 epic and bug before the P2 feature (type), P3 by type then key, the
    // unset priority after them; the canceled P0 last.
    assert_eq!(
        ranked(&shown),
        json!({
            "projects": [[epic, [
                [claimed, 0], [p2_bug, 3], [p2_feature, 4], [p3, 5], [unset, 7]
            ]]],
            "unassigned": [[lone_p1, 1], [lone_p3, 6], [canceled, 8]],
        }),
        "each project and the tickets of no epic in the next order, P2 before P3, each with its \
         position across the space; the epic takes position 2"
    );
    fs::remove_dir_all(base).unwrap();
}
