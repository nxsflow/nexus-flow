//! The factory's writes in the browser package (RFC 0013, "The browser package", **Writes.**),
//! tested natively: `factoryAccept(spaceId, key)`, `factoryDecline(spaceId, key, why)` and
//! `factoryEdit(spaceId, target, markdown, why)`, each as its `nxs factory` command, with the same
//! person-only rule: the browser is a person's device. A merge that collides rejects with
//! `conflict`, naming the blocks, and changes nothing.

use std::fs;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::pin;
use std::sync::Arc;
use std::task::{Context, Poll, Wake, Waker};
use std::thread::{self, Thread};

use nexus_flow_browser::{factory_accept, factory_decline, factory_edit, factory_part};
use nexus_flow_facade::{
    DataDir, DeviceKeys, Engine, NewFactoryProposal, Options, SpaceId, SpaceKind,
};
use nexus_flow_store::data_dir::Platform;
use nexus_flow_store::space::init;
use nexus_flow_store::testing::factory::write_rule;
use serde_json::Value;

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
            "# Config\n\nOne.\n\nTwo.\n",
            "2026-12-28T10:00:00Z",
        ));
        let engine = block_on(Engine::open_with(&repo, setup)).unwrap();
        let space = block_on(engine.listed_spaces())
            .unwrap()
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

    fn propose(&self, markdown: &str) -> String {
        block_on(self.engine.factory_propose(NewFactoryProposal {
            target: "config".to_owned(),
            markdown: markdown.to_owned(),
            why: "Better.".to_owned(),
            ticket: None,
        }))
        .unwrap()
        .key
    }

    fn markdown(&mut self) -> String {
        let space = self.space;
        let part = block_on(factory_part(&mut self.engine, space, "config", None)).unwrap();
        part.unwrap().markdown.unwrap()
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

#[test]
fn a_person_edits_accepts_and_declines_in_the_browser() {
    let mut repo = Repo::new("browser-factory-writes");
    let space = repo.space;
    let merges = repo.propose("# Config\n\nUno.\n\nTwo.\n");
    let conflicts = repo.propose("# Config\n\nOne.\n\nZwei.\n");
    let declined = repo.propose("# Config\n");

    let edited = json_of(
        &block_on(factory_edit(
            &mut repo.engine,
            space,
            "config",
            "# Config\n\nOne.\n\nDos.\n",
            "Clearer.",
        ))
        .unwrap(),
    );
    assert_eq!(edited["target"], "config");
    assert_eq!(edited["markdown"], "# Config\n\nOne.\n\nDos.\n");
    assert_eq!(edited["lastChange"]["why"], "Clearer.");

    let accepted = json_of(&block_on(factory_accept(&mut repo.engine, space, &merges)).unwrap());
    assert_eq!(accepted["status"], "accepted");
    assert_eq!(accepted["statusBy"]["role"], "owner");
    assert_eq!(repo.markdown(), "# Config\n\nUno.\n\nDos.\n");

    let refused = block_on(factory_accept(&mut repo.engine, space, &conflicts)).unwrap_err();
    assert_eq!(refused.kind, "conflict");
    assert!(refused.message.contains("Dos."), "{}", refused.message);
    assert_eq!(repo.markdown(), "# Config\n\nUno.\n\nDos.\n");

    let shown = json_of(
        &block_on(factory_decline(
            &mut repo.engine,
            space,
            &declined,
            "Too short.",
        ))
        .unwrap(),
    );
    assert_eq!(shown["status"], "declined");
    assert_eq!(shown["statusComment"], "Too short.");
    let again = block_on(factory_decline(
        &mut repo.engine,
        space,
        &declined,
        "Again.",
    ))
    .unwrap_err();
    assert_eq!(again.kind, "not-open");
}

#[test]
fn the_writes_refuse_what_nxs_refuses() {
    let mut repo = Repo::new("browser-factory-refusals");
    let space = repo.space;

    let unknown = block_on(factory_accept(&mut repo.engine, space, "zz.9")).unwrap_err();
    assert_eq!(unknown.kind, "not-found");
    let empty = block_on(factory_edit(&mut repo.engine, space, "config", "", "Why.")).unwrap_err();
    assert_eq!(empty.kind, "invalid");
    let target = block_on(factory_edit(
        &mut repo.engine,
        space,
        "nonsense",
        "# A\n",
        "Why.",
    ))
    .unwrap_err();
    assert_eq!(target.kind, "invalid");
    let why = block_on(factory_edit(
        &mut repo.engine,
        space,
        "config",
        "# A\n",
        " ",
    ))
    .unwrap_err();
    assert_eq!(why.kind, "invalid");
    let html = block_on(factory_edit(
        &mut repo.engine,
        space,
        "config",
        "# A\n\n<!-- to fill in -->\n",
        "Why.",
    ))
    .unwrap_err();
    assert_eq!(html.kind, "invalid", "{}", html.message);
    assert!(html.message.contains("line 3"), "{}", html.message);
    let reason = repo.propose("# Config\n");
    let no_reason = block_on(factory_decline(&mut repo.engine, space, &reason, "")).unwrap_err();
    assert_eq!(no_reason.kind, "invalid");
    assert_eq!(
        repo.markdown(),
        "# Config\n\nOne.\n\nTwo.\n",
        "nothing was written"
    );
}
