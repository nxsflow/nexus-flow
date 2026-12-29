//! `engine.addSession(request, answers, { spaceId, role: "pm", sessionName })` (RFC 0012, "The
//! browser package's calls for the one page", "Roles: nexus-flow's and NoCentralDB's"; NoCentralDB
//! NOC-1004), tested natively through the seam on a device of the account, against NoCentralDB's
//! in-process test relay: the session's request is accepted with the repository space as admin and
//! pm's ad-hoc space as reader, and the browser then writes the session's `pm` role record in both,
//! with `added` and `sessionName`. A wrong word rejects with `wrong-word` and leaves the request
//! open; an ad-hoc space a failed request left empty is taken by the next session instead of
//! another; options that are not `{ spaceId, role: "pm", sessionName }` reject as `invalid`.
//!
//! NXS-659: with `coordination`, the repository's coordination space, the same accept adds the
//! session there as writer, with the `pm` role record and the same tag as in the repository space,
//! and to the coordination's factory space as reader, also while the coordination is held but not
//! open; a space that is no coordination rejects with `not-a-coordination-space` and leaves the request
//! open.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use nexus_flow_browser::{add_session, AddedSession};
use nexus_flow_facade::{
    AccountRequest, AccountRequestsFollowing, DataDir, DeviceKeys, Engine, Options,
};
use nexus_flow_store::config::Config;
use nexus_flow_store::data_dir::Platform;
use nexus_flow_store::id::SpaceId;
use nexus_flow_store::members;
use nexus_flow_store::opened;
use nexus_flow_store::repo_root::RepoRoot;
use nexus_flow_store::space::init;
use nexus_flow_store::sync;
use nexus_flow_store::testing::pairing::Asking;
use nexus_flow_store::testing::relay::Relay;

const SESSION_NAME: &str = "nxs session pm on runner-7f3a";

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

/// The SDK's calls read Tokio's timers, so each step runs on a runtime of its own.
fn on_runtime<F: std::future::Future>(future: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(future)
}

/// A device of an account with a repository space, syncing through a relay that allows it: the
/// browser's device database, on which the page adds a session.
struct Device {
    base: PathBuf,
    repo: PathBuf,
    options: Options,
    relay: Relay,
    identity: String,
}

impl Device {
    fn new(test: &str) -> Device {
        let base = scratch(test);
        let repo = base.join("repo");
        let options = options(&base.join("data"));
        on_runtime(init(&repo, &options.data, options.keys.clone())).unwrap();
        let relay = on_runtime(Relay::allowing(&options.data, options.keys.clone()));
        sync::set_relay(&options.data, &relay.url().parse().unwrap()).unwrap();
        let mut engine = on_runtime(Engine::open_with(&repo, options.clone())).unwrap();
        let identity = engine.account_identity().unwrap();
        // Following the requests once, until the sync caught up, puts the account's mailbox
        // record at the relay.
        on_runtime(async {
            let _following = engine
                .pairing_requests(Some(Duration::from_secs(30)))
                .await
                .unwrap();
        });
        drop(engine);
        Device {
            base,
            repo,
            options,
            relay,
            identity,
        }
    }

    fn engine(&self) -> Engine {
        on_runtime(Engine::open_with(&self.repo, self.options.clone())).unwrap()
    }

    /// The repository space `init` created, where the device is admin.
    fn repository(&self) -> SpaceId {
        let root = RepoRoot::find(&self.repo).unwrap();
        Config::read(&root).unwrap().repository.parse().unwrap()
    }

    /// A pm session that asks the account to be paired.
    fn session(&self, name: &str) -> Asking {
        let folder = self.base.join(name);
        fs::create_dir_all(&folder).unwrap();
        on_runtime(Asking::agent(&folder, &self.relay.url(), &self.identity))
    }

    /// The spaces the device's database holds that a page reads.
    fn spaces(&self) -> Vec<SpaceId> {
        let opened = on_runtime(opened::repository(
            &self.repo,
            &self.options.data,
            self.options.keys.clone(),
        ))
        .unwrap();
        on_runtime(nexus_flow_store::memory::spaces(&opened)).unwrap()
    }

    /// The role record of `member` in `space`, read from the device's database.
    fn record(&self, space: SpaceId, member: &str) -> Option<members::SessionRecord> {
        let opened = on_runtime(opened::repository(
            &self.repo,
            &self.options.data,
            self.options.keys.clone(),
        ))
        .unwrap();
        on_runtime(members::record_of(&opened, space, member)).unwrap()
    }
}

impl Device {
    /// Creates the repository's coordination space, which the device then holds without it being
    /// open: the database names it no more in `nexus-flow.toml`, as a page's database, which
    /// opens a space as it reads it, may not have it open when the session is added.
    fn coordination(&self) -> SpaceId {
        on_runtime(self.engine().coordination_create(Some("app"))).unwrap();
        let root = RepoRoot::find(&self.repo).unwrap();
        let coordination: SpaceId = Config::read(&root)
            .unwrap()
            .coordination
            .expect("nexus-flow.toml names the coordination")
            .parse()
            .unwrap();
        let file = self.repo.join("nexus-flow.toml");
        let text = fs::read_to_string(&file).unwrap();
        let kept: String = text
            .lines()
            .filter(|l| !l.starts_with("coordination"))
            .map(|l| format!("{l}\n"))
            .collect();
        fs::write(&file, kept).unwrap();
        coordination
    }
}

impl Drop for Device {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

/// The open request the engine received, once one arrived, with the engine's follow.
async fn arrived(engine: &Engine) -> (AccountRequestsFollowing, AccountRequest) {
    let following = engine.follow_account_requests().await.unwrap();
    let until = Instant::now() + Duration::from_secs(30);
    loop {
        let mut open = engine.account_requests().unwrap();
        if !open.is_empty() {
            return (following, open.remove(0));
        }
        assert!(Instant::now() < until, "no request arrived");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

/// The two words `session` shows once challenged, read on a thread of its own, since its wait
/// runs a runtime of its own.
fn shown(session: &Asking) -> [String; 2] {
    std::thread::scope(|s| s.spawn(|| session.challenged().words).join().unwrap())
}

fn options_for(space: SpaceId) -> serde_json::Value {
    serde_json::json!({
        "spaceId": space.to_string(),
        "role": "pm",
        "sessionName": SESSION_NAME,
    })
}

#[test]
fn the_session_joins_the_repository_space_as_admin_and_its_ad_hoc_space_as_reader() {
    let device = Device::new("add-session");
    let repository = device.repository();
    let before = device.spaces();
    let session = device.session("pm");
    let engine = device.engine();

    let added: AddedSession = on_runtime(async {
        let (_following, request) = arrived(&engine).await;
        request.challenge().await.unwrap();
        let [first, second] = shown(&session);
        let wrong = add_session(
            &engine,
            &request,
            [first.as_str(), "wrong"],
            &options_for(repository),
        )
        .await
        .unwrap_err();
        assert_eq!(wrong.kind, "wrong-word", "{}", wrong.message);
        add_session(
            &engine,
            &request,
            [first.as_str(), second.as_str()],
            &options_for(repository),
        )
        .await
        .expect("the request stayed open, and the two words add the session")
    });
    session
        .outcome()
        .expect("the session completed its pairing");
    drop(engine);

    assert_eq!(added.member_id, session.member(), "the request named it so");
    assert_eq!(added.spaces.len(), 3, "{:?}", added.spaces);
    assert_eq!(
        added.spaces[0],
        repository.to_string(),
        "the repository space first"
    );
    let ad_hoc: SpaceId = added.spaces[1].parse().unwrap();
    assert!(!before.contains(&ad_hoc), "pm's ad-hoc space is new");
    let factory: SpaceId = added.spaces[2].parse().unwrap();
    assert!(
        before.contains(&factory),
        "the repository's factory space, which nxs init made, last"
    );
    let in_factory = device
        .record(factory, &added.member_id)
        .expect("the session's record in the repository's factory space");
    assert_eq!(in_factory.role.as_deref(), Some("pm"), "{in_factory:?}");
    assert_eq!(in_factory.tag, None, "no tag in a factory space");
    assert_eq!(
        in_factory.access.as_deref(),
        Some("reader"),
        "a reader of the factory space"
    );
    let in_repository = device
        .record(repository, &added.member_id)
        .expect("the session's record in the repository space");
    let in_ad_hoc = device
        .record(ad_hoc, &added.member_id)
        .expect("the session's record in its ad-hoc space");
    for record in [&in_repository, &in_ad_hoc] {
        assert_eq!(record.role.as_deref(), Some("pm"), "{record:?}");
        assert_eq!(
            record.session_name.as_deref(),
            Some(SESSION_NAME),
            "{record:?}"
        );
        let at = record.added.as_deref().expect("when it was added");
        assert!(at.len() == 20 && at.ends_with('Z'), "{at}");
        assert!(record.tag.is_some(), "a ticket tag: {record:?}");
    }
    assert_eq!(in_repository.tag, in_ad_hoc.tag, "the same tag in both");
    assert_eq!(
        in_repository.access.as_deref(),
        Some("admin"),
        "admin of the repository space"
    );
    assert_eq!(
        in_ad_hoc.access.as_deref(),
        Some("reader"),
        "a reader of its ad-hoc space"
    );
}

#[test]
fn an_ad_hoc_space_a_declined_request_left_empty_is_taken_by_the_next_session() {
    let device = Device::new("add-session-reuse");
    let repository = device.repository();
    let before = device.spaces();
    let declined = device.session("pm-declined");
    let engine = device.engine();
    on_runtime(async {
        let (_following, request) = arrived(&engine).await;
        request.challenge().await.unwrap();
        let wrong = add_session(&engine, &request, ["no", "words"], &options_for(repository)).await;
        assert_eq!(wrong.unwrap_err().kind, "wrong-word");
        request.decline().await.unwrap();
    });
    assert!(
        declined.outcome().is_err(),
        "the first session was declined"
    );
    drop(engine);
    let left: Vec<SpaceId> = device
        .spaces()
        .into_iter()
        .filter(|s| !before.contains(s))
        .collect();
    assert_eq!(left.len(), 1, "one ad-hoc space was made: {left:?}");

    let session = device.session("pm");
    let engine = device.engine();
    let added = on_runtime(async {
        let (_following, request) = arrived(&engine).await;
        request.challenge().await.unwrap();
        let [first, second] = shown(&session);
        add_session(
            &engine,
            &request,
            [first.as_str(), second.as_str()],
            &options_for(repository),
        )
        .await
        .unwrap()
    });
    session.outcome().unwrap();
    drop(engine);

    assert_eq!(
        added.spaces[1],
        left[0].to_string(),
        "the empty space is taken"
    );
    let after: Vec<SpaceId> = device
        .spaces()
        .into_iter()
        .filter(|s| !before.contains(s))
        .collect();
    assert_eq!(after, left, "and no other is made");
}

#[test]
fn options_that_are_not_a_pm_session_in_a_space_reject_as_invalid() {
    let device = Device::new("add-session-options");
    let repository = device.repository();
    let session = device.session("pm");
    let engine = device.engine();
    on_runtime(async {
        let (_following, request) = arrived(&engine).await;
        request.challenge().await.unwrap();
        let [first, second] = shown(&session);
        for options in [
            serde_json::json!({ "spaceId": repository.to_string(), "role": "coder", "sessionName": SESSION_NAME }),
            serde_json::json!({ "spaceId": "no space", "role": "pm", "sessionName": SESSION_NAME }),
            serde_json::json!({ "spaceId": repository.to_string(), "role": "pm" }),
            serde_json::json!({ "spaceId": repository.to_string(), "role": "pm", "sessionName": "" }),
            serde_json::json!({ "spaceId": repository.to_string(), "role": "pm", "sessionName": SESSION_NAME, "coordination": "no space" }),
            serde_json::Value::Null,
        ] {
            let refused = add_session(
                &engine,
                &request,
                [first.as_str(), second.as_str()],
                &options,
            )
            .await
            .unwrap_err();
            assert_eq!(refused.kind, "invalid", "{options}: {}", refused.message);
        }
        add_session(
            &engine,
            &request,
            [first.as_str(), second.as_str()],
            &options_for(repository),
        )
        .await
        .expect("nothing was answered, so the request is still open");
    });
    session.outcome().unwrap();
}

fn options_with(space: SpaceId, coordination: SpaceId) -> serde_json::Value {
    serde_json::json!({
        "spaceId": space.to_string(),
        "role": "pm",
        "sessionName": SESSION_NAME,
        "coordination": coordination.to_string(),
    })
}

#[test]
fn with_coordination_the_session_joins_the_coordination_with_the_same_tag_and_its_factory_space() {
    let device = Device::new("add-session-coordination");
    let repository = device.repository();
    let coordination = device.coordination();
    let before = device.spaces();
    let session = device.session("pm");
    let engine = device.engine();

    let added: AddedSession = on_runtime(async {
        let (_following, request) = arrived(&engine).await;
        request.challenge().await.unwrap();
        let [first, second] = shown(&session);
        add_session(
            &engine,
            &request,
            [first.as_str(), second.as_str()],
            &options_with(repository, coordination),
        )
        .await
        .expect("the session is added to the coordination too")
    });
    session.outcome().unwrap();
    drop(engine);

    assert_eq!(added.spaces.len(), 5, "{:?}", added.spaces);
    assert_eq!(added.spaces[0], repository.to_string());
    assert_eq!(
        added.spaces[3],
        coordination.to_string(),
        "the coordination after the repository's spaces"
    );
    let factory: SpaceId = added.spaces[4].parse().unwrap();
    assert!(
        before.contains(&factory) && factory != coordination,
        "the coordination's factory space, last"
    );
    let in_repository = device.record(repository, &added.member_id).unwrap();
    let in_coordination = device
        .record(coordination, &added.member_id)
        .expect("the session's record in the coordination");
    assert_eq!(
        in_coordination.role.as_deref(),
        Some("pm"),
        "{in_coordination:?}"
    );
    assert_eq!(in_coordination.access.as_deref(), Some("writer"));
    assert_eq!(in_coordination.session_name.as_deref(), Some(SESSION_NAME));
    assert!(in_coordination.added.is_some(), "{in_coordination:?}");
    assert!(
        in_coordination.tag.is_some(),
        "a tag in the coordination, though it is not open: {in_coordination:?}"
    );
    assert_eq!(
        in_coordination.tag, in_repository.tag,
        "the same tag as in the repository space"
    );
    let in_factory = device
        .record(factory, &added.member_id)
        .expect("the session's record in the coordination's factory space");
    assert_eq!(in_factory.role.as_deref(), Some("pm"));
    assert_eq!(in_factory.access.as_deref(), Some("reader"));
    assert_eq!(in_factory.tag, None, "no tag in a factory space");
}

#[test]
fn a_coordination_that_is_no_coordination_space_rejects_and_leaves_the_request_open() {
    let device = Device::new("add-session-not-a-coordination");
    let repository = device.repository();
    let session = device.session("pm");
    let engine = device.engine();
    on_runtime(async {
        let (_following, request) = arrived(&engine).await;
        request.challenge().await.unwrap();
        let [first, second] = shown(&session);
        let refused = add_session(
            &engine,
            &request,
            [first.as_str(), second.as_str()],
            &options_with(repository, repository),
        )
        .await
        .unwrap_err();
        assert_eq!(
            refused.kind, "not-a-coordination-space",
            "{}",
            refused.message
        );
        assert_eq!(refused.code, Some("not_a_coordination_space"));
        add_session(
            &engine,
            &request,
            [first.as_str(), second.as_str()],
            &options_for(repository),
        )
        .await
        .expect("nothing was answered, so the request is still open");
    });
    session.outcome().unwrap();
}

/// A repository space the page's database holds without having opened it gets the session's tag
/// too, as the coordination does: here the engine is opened on the coordination alone.
#[test]
fn a_repository_space_held_but_not_open_gets_the_same_tag() {
    let device = Device::new("add-session-repository-not-open");
    let repository = device.repository();
    let coordination = device.coordination();
    let session = device.session("pm");
    let engine = on_runtime(Engine::open_space_with(
        coordination,
        None,
        device.options.clone(),
    ))
    .unwrap();

    let added: AddedSession = on_runtime(async {
        let (_following, request) = arrived(&engine).await;
        request.challenge().await.unwrap();
        let [first, second] = shown(&session);
        add_session(
            &engine,
            &request,
            [first.as_str(), second.as_str()],
            &options_with(repository, coordination),
        )
        .await
        .expect("the session is added")
    });
    session.outcome().unwrap();
    drop(engine);

    let in_repository = device.record(repository, &added.member_id).unwrap();
    let in_coordination = device.record(coordination, &added.member_id).unwrap();
    assert!(
        in_repository.tag.is_some(),
        "a tag in the repository space, though it is not open: {in_repository:?}"
    );
    assert_eq!(
        in_repository.tag, in_coordination.tag,
        "the same tag in both"
    );
}
