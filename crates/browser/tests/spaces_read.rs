//! One engine reads the board of whichever space a page asks for (NXS-551), tested natively
//! through the seam: a database that holds two repository spaces answers `tickets(spaceId)` from
//! the space named, and from the other one when the page names that, and an empty board for a
//! space it does not hold. The round through a relay, with a database in memory, is the store's
//! `memory_spaces.rs`.

use std::fs;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::pin;
use std::sync::Arc;
use std::task::{Context, Poll, Wake, Waker};
use std::thread::{self, Thread};

use nexus_flow_browser::read_of;
use nexus_flow_facade::{DataDir, DeviceKeys, Engine, NewTicket, Options, SpaceId};
use nexus_flow_store::data_dir::Platform;
use nexus_flow_store::space::init;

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

fn create(repo: &Path, options: Options, title: &str) {
    let engine = block_on(Engine::open_with(repo, options)).unwrap();
    let new = NewTicket {
        kind: "feature".to_owned(),
        title: title.to_owned(),
        description: "Why it exists".to_owned(),
        ..NewTicket::default()
    };
    block_on(engine.ticket_create(new)).unwrap();
}

fn space_of(repo: &Path) -> SpaceId {
    let text = fs::read_to_string(repo.join("nexus-flow.toml")).unwrap();
    let line = text.lines().find(|l| l.starts_with("repository")).unwrap();
    line.split('"').nth(1).unwrap().parse().unwrap()
}

/// The titles of every ticket on the board of `space`.
fn titles(engine: &mut Engine, space: SpaceId) -> Vec<String> {
    let board = block_on(read_of(engine, space)).unwrap();
    let mut titles: Vec<String> = board
        .projects
        .iter()
        .flat_map(|p| p.tickets.iter())
        .chain(board.unassigned.iter())
        .map(|t| t.title.clone())
        .collect();
    titles.sort();
    titles
}

#[test]
fn one_engine_reads_the_board_of_each_space_its_database_holds() {
    let base = scratch("spaces-read");
    let (alpha, beta) = (base.join("repo"), base.join("beta"));
    fs::create_dir_all(&beta).unwrap();
    let setup = options(&base.join("data"));
    block_on(init(&alpha, &setup.data, setup.keys.clone())).unwrap();
    block_on(init(&beta, &setup.data, setup.keys.clone())).unwrap();
    create(&alpha, options(&base.join("data")), "Alpha's ticket");
    create(&beta, options(&base.join("data")), "Beta's ticket");
    let (a, b) = (space_of(&alpha), space_of(&beta));

    let mut engine = block_on(Engine::open_with(&alpha, setup)).unwrap();
    assert_eq!(titles(&mut engine, b), ["Beta's ticket"]);
    assert_eq!(titles(&mut engine, a), ["Alpha's ticket"]);
    assert_eq!(titles(&mut engine, b), ["Beta's ticket"], "and back again");
    let none: SpaceId = "0123456789abcdef0123456789abcdef".parse().unwrap();
    assert!(
        titles(&mut engine, none).is_empty(),
        "a space the database does not hold has an empty board"
    );
    drop(engine);
    fs::remove_dir_all(base).unwrap();
}
