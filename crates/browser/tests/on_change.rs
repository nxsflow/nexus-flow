//! What `onChange(listener)` reports after a sync (RFC 0013, "The browser package", **Changes,
//! without polling.**), tested natively: the engine keeps a snapshot of each space it read, and
//! [`changed`] names what differs between the snapshot before a sync and the one after, any of
//! `tickets`, `goals`, `decisions`, `factory` and `proposals`. A change in the factory space is
//! named under the repository space it belongs to. The first snapshot of a space names every kind.

use std::fs;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::pin;
use std::sync::Arc;
use std::task::{Context, Poll, Wake, Waker};
use std::thread::{self, Thread};

use nexus_flow_browser::{changed, snapshot, CHANGES};
use nexus_flow_facade::{
    DataDir, DeviceKeys, Engine, NewFactoryProposal, NewTicket, Options, SpaceId, SpaceKind,
};
use nexus_flow_store::data_dir::Platform;
use nexus_flow_store::space::init;
use nexus_flow_store::testing::factory::write_rule;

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

fn scratch(test: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("nxs-browser-{test}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("repo")).unwrap();
    dir.canonicalize().unwrap()
}

fn options(path: &Path) -> Options {
    let root = path.to_path_buf();
    let data = DataDir::resolve(Platform::Linux, move |name| {
        (name == "NXS_DATA_DIR").then(|| root.clone().into_os_string())
    })
    .unwrap();
    let keys = DeviceKeys::File(data.root().join("device.keys"));
    Options { data, keys }
}

fn repository(engine: &Engine) -> SpaceId {
    block_on(engine.listed_spaces())
        .unwrap()
        .iter()
        .find(|s| s.kind == Some(SpaceKind::Repository))
        .unwrap()
        .space
}

#[test]
fn each_kind_of_change_is_named_under_the_repository_space() {
    let base = scratch("on-change");
    let repo = base.join("repo");
    let setup = options(&base.join("data"));
    block_on(init(&repo, &setup.data, setup.keys.clone())).unwrap();
    let write = |markdown: &str, at: &str| {
        block_on(write_rule(
            &repo,
            &setup.data,
            setup.keys.clone(),
            "config",
            markdown,
            at,
        ))
    };
    write("# Config\n", "2026-12-28T10:00:00Z");
    let open = || block_on(Engine::open_with(&repo, setup.clone())).unwrap();
    let mut engine = open();
    let space = repository(&engine);

    let first = block_on(snapshot(&mut engine, space)).unwrap();
    assert_eq!(
        changed(None, &first),
        CHANGES,
        "a first snapshot names every kind"
    );
    assert!(changed(Some(&first), &first).is_empty(), "nothing changed");

    block_on(engine.factory_propose(NewFactoryProposal {
        target: "config".to_owned(),
        markdown: "# Config\n\nMore.\n".to_owned(),
        why: "More.".to_owned(),
        ticket: None,
    }))
    .unwrap();
    let proposed = block_on(snapshot(&mut engine, space)).unwrap();
    assert_eq!(
        changed(Some(&first), &proposed),
        ["factory", "proposals"],
        "a new proposal, which the part lists as open"
    );

    drop(engine);
    write("# Config\n\nTwo.\n", "2026-12-28T11:00:00Z");
    let mut engine = open();
    let edited = block_on(snapshot(&mut engine, space)).unwrap();
    assert_eq!(
        changed(Some(&proposed), &edited),
        ["factory", "proposals"],
        "a changed rule, under the repository space; its open proposal is stale now"
    );

    block_on(engine.ticket_create(NewTicket {
        kind: "feature".to_owned(),
        title: "A ticket".to_owned(),
        description: "Why it exists".to_owned(),
        ..NewTicket::default()
    }))
    .unwrap();
    let ticketed = block_on(snapshot(&mut engine, space)).unwrap();
    assert_eq!(changed(Some(&edited), &ticketed), ["tickets"]);

    drop(engine);
    fs::remove_dir_all(&base).unwrap();
}
