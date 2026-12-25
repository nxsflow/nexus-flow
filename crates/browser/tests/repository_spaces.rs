//! `engine.findRepositorySpaces(origin)` and `engine.createRepositorySpace(origin)` (NXS-607; RFC
//! 0012, "The browser package's calls for the one page"), tested natively through the seam: the
//! answers' shapes, `{ own, others }` of `HeldSpace` with `tickets` and `lastChange`, and one
//! `HeldSpace`, the link's repository checked before anything is read or created
//! (`origin-invalid`), and a space only a teammate holds refused as `space-of-other-account`.
//! Which spaces count as the account's own, against a relay, and how many tickets a space holds,
//! is the store's `memory_repository.rs`.

use std::fs;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::pin;
use std::sync::Arc;
use std::task::{Context, Poll, Wake, Waker};
use std::thread::{self, Thread};

use nexus_flow_browser::{
    create_repository_space, failure, find_repository_spaces, repository_space_failure, FoundSpace,
    FoundSpaces,
};
use nexus_flow_facade::{
    CaughtUpError, DataDir, DeviceKeys, Engine, Error, InitError, Options, RepositorySpaceError,
    SpaceId,
};
use nexus_flow_store::data_dir::Platform;
use nexus_flow_store::space::init;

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

/// An engine of a device of an account, without a relay.
fn engine(base: &Path) -> Engine {
    let options = options(&base.join("data"));
    let repo = base.join("repo");
    block_on(init(&repo, &options.data, options.keys.clone())).unwrap();
    block_on(Engine::open_with(&repo, options)).unwrap()
}

#[test]
fn the_space_created_comes_back_as_held_and_is_found_as_the_accounts_own() {
    let base = scratch("repository-spaces-create");
    let mut engine = engine(&base);

    let created = block_on(create_repository_space(
        &mut engine,
        "github.com",
        "NxsFlow",
        "Project",
        None,
    ))
    .unwrap();
    assert_eq!(created.kind, Some("repository"));
    assert_eq!(
        (
            created.host.as_deref(),
            created.org.as_deref(),
            created.repo.as_deref()
        ),
        (Some("github.com"), Some("NxsFlow"), Some("Project"))
    );
    assert_eq!(created.relay_url, None, "no relay given");

    let found = block_on(find_repository_spaces(
        &engine,
        "github.com",
        "nxsflow",
        "project",
        None,
    ))
    .unwrap();
    assert_eq!(
        found,
        FoundSpaces {
            own: vec![FoundSpace {
                held: created.clone(),
                tickets: 0,
                last_change: None,
            }],
            others: Vec::new(),
        }
    );
    let json = serde_json::to_value(&found).unwrap();
    assert_eq!(json["own"][0]["spaceId"], created.space_id.as_str());
    assert_eq!(
        json["own"][0]["tickets"], 0,
        "beside the fields of spaces()"
    );
    assert_eq!(json["own"][0]["lastChange"], serde_json::Value::Null);
    assert_eq!(json["others"], serde_json::json!([]));
    drop(engine);
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_repository_that_does_not_hold_is_refused_before_anything_is_created() {
    let base = scratch("repository-spaces-invalid");
    let mut engine = engine(&base);

    let refused = block_on(create_repository_space(
        &mut engine,
        "localhost",
        "org",
        "repo",
        None,
    ))
    .unwrap_err();
    assert_eq!(refused.kind, "origin-invalid");
    let refused = block_on(find_repository_spaces(
        &engine,
        "github.com",
        "org",
        "repo.git",
        None,
    ))
    .unwrap_err();
    assert_eq!(refused.kind, "origin-invalid");
    let held = block_on(engine.listed_spaces()).unwrap();
    assert_eq!(
        held.len(),
        2,
        "only the spaces init made, the repository space and its factory space: {held:?}"
    );
    drop(engine);
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_space_only_a_teammate_holds_rejects_as_space_of_other_account() {
    let refused = repository_space_failure(&RepositorySpaceError::SpaceOfOtherAccount);
    assert_eq!(refused.kind, "space-of-other-account");
    let failed = repository_space_failure(&RepositorySpaceError::Database(InitError::Database {
        message: "the database failed".to_owned(),
    }));
    assert_eq!(failed.kind, "other");
    assert!(
        failed.message.contains("the database failed"),
        "{}",
        failed.message
    );
}

#[test]
fn a_sync_of_a_space_the_relay_did_not_admit_rejects_as_not_admitted() {
    let space: SpaceId = "0123456789abcdef0123456789abcdef".parse().unwrap();
    let refused = failure(&Error::CaughtUp(CaughtUpError::NotAdmitted {
        space,
        code: "admission_failed".to_owned(),
    }));
    assert_eq!(refused.kind, "not-admitted");
    assert!(
        refused.message.contains("admission_failed"),
        "{}",
        refused.message
    );
}
