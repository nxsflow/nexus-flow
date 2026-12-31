//! Installing the factory's defaults from the browser (RFC 0013, "The browser package"), tested
//! natively: `factoryInstall(spaceId)` runs `nxs factory install` for a space the browser created
//! and answers its report, the parts only, since the browser has no checkout for the merge gate's
//! workflow. `factoryParts` then gives each shipped part its `installState`: `current`,
//! `older_default`, `team` or `retired`; GENESIS, which no install writes, has none.

use std::fs;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::pin;
use std::sync::Arc;
use std::task::{Context, Poll, Wake, Waker};
use std::thread::{self, Thread};

use nexus_flow_browser::{factory_edit, factory_install, factory_parts};
use nexus_flow_facade::{DataDir, DeviceKeys, Engine, Options, SpaceId, SpaceKind};
use nexus_flow_store::data_dir::Platform;
use nexus_flow_store::space::init;
use serde_json::{json, Value};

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

fn json_of<T: serde::Serialize>(value: &T) -> Value {
    serde_json::to_value(value).unwrap()
}

/// The coder role as nexus-flow shipped it before NXS-636: an earlier default.
const EARLIER_CODER: &str = include_str!("../../facade/tests/fixtures/earlier-defaults/coder.md");

/// A repository space whose factory space holds no part yet.
struct Repo {
    base: PathBuf,
    engine: Engine,
    space: SpaceId,
}

impl Repo {
    fn new(test: &str) -> Repo {
        let base = scratch(test);
        let repo = base.join("repo");
        let setup = options(&base.join("data"));
        block_on(init(&repo, &setup.data, setup.keys.clone())).unwrap();
        let engine = block_on(Engine::open_with(&repo, setup)).unwrap();
        let held = block_on(engine.listed_spaces()).unwrap();
        let space = held
            .iter()
            .find(|s| s.kind == Some(SpaceKind::Repository))
            .unwrap()
            .space;
        Repo {
            base,
            engine,
            space,
        }
    }

    fn states(&mut self) -> Vec<(String, Value)> {
        let parts = json_of(&block_on(factory_parts(&mut self.engine, self.space)).unwrap());
        parts
            .as_array()
            .unwrap()
            .iter()
            .map(|p| {
                (
                    p["target"].as_str().unwrap().to_owned(),
                    p["installState"].clone(),
                )
            })
            .collect()
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

const PARTS: [&str; 8] = [
    "config",
    "factory",
    "merge-gate-prompt",
    "merge-gate-rules",
    "merge-gate-schema",
    "role:coder",
    "role:pm",
    "status-note",
];

#[test]
fn install_writes_every_part_and_answers_its_report() {
    let mut repo = Repo::new("browser-install");
    let space = repo.space;

    let report = json_of(&block_on(factory_install(&mut repo.engine, space)).unwrap());

    let written: Vec<Value> = PARTS
        .iter()
        .map(|part| json!({"part": part, "state": "written"}))
        .collect();
    assert_eq!(report, json!({ "parts": written }));
    let again = json_of(&block_on(factory_install(&mut repo.engine, space)).unwrap());
    assert!(again["parts"]
        .as_array()
        .unwrap()
        .iter()
        .all(|p| p["state"] == "current"));
    let states = repo.states();
    for part in PARTS {
        let state = &states.iter().find(|(t, _)| t == part).unwrap().1;
        assert_eq!(state, "current", "{part}");
    }
}

#[test]
fn each_part_shows_its_install_state() {
    let mut repo = Repo::new("browser-install-states");
    let space = repo.space;
    block_on(factory_install(&mut repo.engine, space)).unwrap();
    block_on(factory_edit(
        &mut repo.engine,
        space,
        "role:coder",
        EARLIER_CODER,
        "As we had it.",
        None,
    ))
    .unwrap();
    block_on(factory_edit(
        &mut repo.engine,
        space,
        "config",
        "# Our config\n",
        "Ours.",
        None,
    ))
    .unwrap();
    block_on(factory_edit(
        &mut repo.engine,
        space,
        "genesis",
        "# Our product\n",
        "Ours.",
        None,
    ))
    .unwrap();

    let states = repo.states();

    let state = |part: &str| states.iter().find(|(t, _)| t == part).unwrap().1.clone();
    assert_eq!(state("role:coder"), "older_default");
    assert_eq!(state("config"), "team");
    assert_eq!(state("factory"), "current");
    assert_eq!(state("genesis"), Value::Null, "no install writes GENESIS");
}
