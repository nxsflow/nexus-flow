//! The factory's reads in the browser package (RFC 0013, "The browser package"), tested natively:
//! `factoryParts`, `factoryPart`, `factoryHistory`, `factoryProposals` and `factoryProposal`, each
//! for the repository space a page opened, which finds its factory space through `spaceFactory`.
//! Each answers the RFC's TypeScript shape, in camel case, with a member named by its tag and role,
//! never by a member id; a space without a factory space answers an empty list or `null`.

use std::fs;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::pin;
use std::sync::Arc;
use std::task::{Context, Poll, Wake, Waker};
use std::thread::{self, Thread};

use nexus_flow_browser::{
    factory_history, factory_part, factory_parts, factory_proposal, factory_proposals, spaces,
};
use nexus_flow_facade::{
    DataDir, DeviceKeys, Engine, NewFactoryProposal, Options, SpaceId, SpaceKind,
};
use nexus_flow_store::data_dir::Platform;
use nexus_flow_store::space::init;
use nexus_flow_store::testing::factory::write_rule;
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

/// A repository space with CONFIG written twice and an open proposal against its first text.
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
        block_on(write_rule(
            &repo,
            &setup.data,
            setup.keys.clone(),
            "config",
            "# Config\n\nOne.\n",
            "2026-12-28T10:00:00Z",
        ));
        let engine = block_on(Engine::open_with(&repo, setup.clone())).unwrap();
        let proposed = block_on(engine.factory_propose(NewFactoryProposal {
            target: "config".to_owned(),
            markdown: "# Config\n\nUno.\n".to_owned(),
            why: "Shorter.".to_owned(),
            ticket: None,
        }))
        .unwrap();
        assert!(proposed.base_version.is_some());
        drop(engine);
        block_on(write_rule(
            &repo,
            &setup.data,
            setup.keys.clone(),
            "config",
            "# Config\n\nOne.\n\nTwo.\n",
            "2026-12-28T11:00:00Z",
        ));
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
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

#[test]
fn the_parts_are_listed_without_their_text_and_one_is_read_with_it() {
    let mut repo = Repo::new("factory-parts");
    let space = repo.space;

    let parts = json_of(&block_on(factory_parts(&mut repo.engine, space)).unwrap());

    let config = &parts[0];
    assert_eq!(config["target"], "config");
    assert_eq!(config["kind"], "text");
    assert_eq!(config["name"], Value::Null);
    assert_eq!(config["retired"], false);
    assert!(
        config.get("markdown").is_none(),
        "the list leaves the text out"
    );
    assert_eq!(config["lastChange"]["why"], "A rule of the test.");
    assert_eq!(config["lastChange"]["source"], "person");
    assert_eq!(config["lastChange"]["at"], "2026-12-28T11:00:00Z");
    assert_eq!(config["lastChange"]["by"]["kind"], "member");
    assert_eq!(config["openProposals"].as_array().unwrap().len(), 1);
    // The text is no shipped default: the team wrote it (NXS-636).
    assert_eq!(config["installState"], "team");

    let shown = json_of(&block_on(factory_part(&mut repo.engine, space, "config", None)).unwrap());
    assert_eq!(shown["markdown"], "# Config\n\nOne.\n\nTwo.\n");
    assert_eq!(shown["version"], config["version"]);
    let history = json_of(&block_on(factory_history(&mut repo.engine, space, "config")).unwrap());
    let first = history[1]["version"].as_str().unwrap().to_owned();
    let earlier = json_of(
        &block_on(factory_part(
            &mut repo.engine,
            space,
            "config",
            Some(&first),
        ))
        .unwrap(),
    );
    assert_eq!(earlier["markdown"], "# Config\n\nOne.\n");
    let missing = block_on(factory_part(&mut repo.engine, space, "role:nobody", None)).unwrap();
    assert_eq!(json_of(&missing), Value::Null, "no such part reads null");
    let unknown = block_on(factory_part(
        &mut repo.engine,
        space,
        "config",
        Some("0000000000000000"),
    ));
    assert_eq!(
        json_of(&unknown.unwrap()),
        Value::Null,
        "no change reaches the version"
    );
    let refused = block_on(factory_part(&mut repo.engine, space, "nonsense", None)).unwrap_err();
    assert_eq!(refused.kind, "invalid");
}

#[test]
fn the_history_is_newest_first_with_people_by_name() {
    let mut repo = Repo::new("factory-history");
    let space = repo.space;

    let history = json_of(&block_on(factory_history(&mut repo.engine, space, "config")).unwrap());

    let changes = history.as_array().unwrap();
    assert_eq!(changes.len(), 2);
    let newest = &changes[0];
    assert_eq!(newest["target"], "config");
    assert_eq!(newest["previous"], changes[1]["version"]);
    assert_eq!(newest["at"], "2026-12-28T11:00:00Z");
    assert_eq!(newest["source"], "person");
    assert_eq!(newest["proposal"], Value::Null);
    assert_eq!(newest["ticket"], Value::Null);
    assert_eq!(newest["gap"], false);
    assert!(newest["diff"].as_str().unwrap().contains("+Two."));
    assert_eq!(
        newest["by"],
        json!({ "kind": "member", "name": null, "role": null, "memberKind": null }),
        "a member id the space does not know is named by nothing, never shown"
    );
}

#[test]
fn proposals_are_listed_newest_first_and_one_is_shown_with_its_diff() {
    let mut repo = Repo::new("factory-proposals");
    let space = repo.space;

    let listed = json_of(&block_on(factory_proposals(&mut repo.engine, space, None)).unwrap());

    let proposal = &listed[0];
    let key = proposal["key"].as_str().unwrap().to_owned();
    assert_eq!(proposal["target"], "config");
    assert_eq!(proposal["status"], "open");
    assert_eq!(proposal["why"], "Shorter.");
    assert_eq!(
        proposal["stale"], true,
        "CONFIG moved on since the proposal was written"
    );
    assert_eq!(proposal["statusBy"], Value::Null);
    assert_eq!(proposal["createdBy"]["kind"], "member");
    assert_eq!(proposal["createdBy"]["role"], "owner");
    assert!(proposal.get("markdown").is_none() && proposal.get("diff").is_none());
    let open = block_on(factory_proposals(&mut repo.engine, space, Some("open"))).unwrap();
    assert_eq!(open.len(), 1);
    let refused = block_on(factory_proposals(&mut repo.engine, space, Some("maybe"))).unwrap_err();
    assert_eq!(refused.kind, "invalid");

    let shown = json_of(&block_on(factory_proposal(&mut repo.engine, space, &key)).unwrap());
    assert_eq!(shown["markdown"], "# Config\n\nUno.\n");
    assert!(shown["diff"].as_str().unwrap().contains("+Uno."));
    assert_eq!(
        json_of(&block_on(factory_proposal(&mut repo.engine, space, "zz.9")).unwrap()),
        Value::Null
    );
}

#[test]
fn a_space_without_a_factory_space_reads_empty_and_factory_spaces_are_listed_by_kind() {
    let mut repo = Repo::new("factory-none");
    let held = block_on(repo.engine.listed_spaces()).unwrap();
    let factory = held
        .iter()
        .find(|s| s.kind == Some(SpaceKind::Factory))
        .expect("init made the factory space")
        .space;
    let listed = json_of(&spaces(&held, None, None));
    assert!(listed
        .as_array()
        .unwrap()
        .iter()
        .any(|s| s["kind"] == "factory"));

    assert!(block_on(factory_parts(&mut repo.engine, factory))
        .unwrap()
        .is_empty());
    assert_eq!(
        json_of(&block_on(factory_part(&mut repo.engine, factory, "config", None)).unwrap()),
        Value::Null
    );
    assert!(
        block_on(factory_history(&mut repo.engine, factory, "config"))
            .unwrap()
            .is_empty()
    );
    assert!(block_on(factory_proposals(&mut repo.engine, factory, None))
        .unwrap()
        .is_empty());
}

#[test]
fn a_space_the_database_does_not_hold_reads_empty() {
    let mut repo = Repo::new("factory-unheld");
    let unheld: SpaceId = "00112233445566778899aabbccddeeff".parse().unwrap();

    assert!(block_on(factory_parts(&mut repo.engine, unheld))
        .unwrap()
        .is_empty());
    assert_eq!(
        json_of(&block_on(factory_part(&mut repo.engine, unheld, "config", None)).unwrap()),
        Value::Null
    );
    assert!(
        block_on(factory_history(&mut repo.engine, unheld, "config"))
            .unwrap()
            .is_empty()
    );
    assert!(block_on(factory_proposals(&mut repo.engine, unheld, None))
        .unwrap()
        .is_empty());
    assert_eq!(
        json_of(&block_on(factory_proposal(&mut repo.engine, unheld, "ka.1")).unwrap()),
        Value::Null
    );
}
