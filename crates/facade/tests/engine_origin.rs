//! The repository's origin in the space on the seam (RFC 0012, "The repository's origin in the
//! space"): `init` records the git remote `origin` as host, org and repo, an existing space without
//! one receives it at the device's next sync, `Engine::origin()` gives it, and `listed_spaces()`
//! carries it for each space, with no parts at all for a space without an origin.

mod common;

use std::fs;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

use common::{block_on, options, scratch};
use nexus_flow_facade::{init_with, set_relay, Engine, RelayUrl, RepositoryOrigin, SpaceKind};
use nexus_flow_store::testing::relay::Relay;

/// Runs git in `dir`, with no machine configuration; fails the test when git fails.
fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .args(["-c", "init.defaultBranch=main"])
        .args(args)
        .output()
        .expect("git runs");
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

fn origin(host: &str, org: &str, repo: &str) -> RepositoryOrigin {
    RepositoryOrigin {
        host: host.to_owned(),
        org: org.to_owned(),
        repo: repo.to_owned(),
    }
}

#[test]
fn init_records_the_remote_origin_as_host_org_and_repo() {
    let base = scratch("origin-init");
    let repo = base.join("repo");
    git(&repo, &["init", "-q"]);
    git(
        &repo,
        &[
            "remote",
            "add",
            "origin",
            "git@GitHub.com:NxsFlow/Nexus-Flow.git",
        ],
    );
    let setup = options(&base.join("data"));

    block_on(init_with(&repo, setup.clone())).unwrap();

    let engine = block_on(Engine::open_with(&repo, setup)).unwrap();
    assert_eq!(
        block_on(engine.origin()).unwrap(),
        Some(origin("github.com", "NxsFlow", "Nexus-Flow"))
    );
    let listed = block_on(engine.listed_spaces()).unwrap();
    let space = listed
        .iter()
        .find(|s| s.kind == Some(SpaceKind::Repository))
        .expect("the repository space is listed");
    assert_eq!(
        space.origin,
        Some(origin("github.com", "NxsFlow", "Nexus-Flow"))
    );
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_repository_without_a_remote_origin_records_none() {
    let base = scratch("origin-none");
    let repo = base.join("repo");
    git(&repo, &["init", "-q"]);
    git(
        &repo,
        &["remote", "add", "upstream", "https://github.com/a/b"],
    );
    let setup = options(&base.join("data"));

    block_on(init_with(&repo, setup.clone())).unwrap();

    let engine = block_on(Engine::open_with(&repo, setup)).unwrap();
    assert_eq!(block_on(engine.origin()).unwrap(), None);
    let listed = block_on(engine.listed_spaces()).unwrap();
    assert!(listed.iter().all(|s| s.origin.is_none()), "{listed:?}");
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_space_without_an_origin_receives_it_at_the_devices_next_sync() {
    let base = scratch("origin-sync");
    let repo = base.join("repo");
    git(&repo, &["init", "-q"]);
    let setup = options(&base.join("data"));
    block_on(init_with(&repo, setup.clone())).unwrap();
    git(
        &repo,
        &[
            "remote",
            "add",
            "origin",
            "https://github.com/nxsflow/nexus-flow",
        ],
    );
    let relay = block_on(Relay::allowing(&setup.data, setup.keys.clone()));
    let url: RelayUrl = relay.url().parse().unwrap();
    set_relay(&setup, &url).unwrap();
    let mut engine = block_on(Engine::open_with(&repo, setup)).unwrap();
    assert_eq!(block_on(engine.origin()).unwrap(), None);

    let status = block_on(engine.sync(Some(Duration::from_secs(30)))).unwrap();

    assert_eq!(status.unconfirmed, 0, "the origin's write is synced too");
    assert_eq!(
        block_on(engine.origin()).unwrap(),
        Some(origin("github.com", "nxsflow", "nexus-flow"))
    );
    drop(engine);
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_space_keeps_the_origin_first_written_when_the_remote_changes() {
    let base = scratch("origin-kept");
    let repo = base.join("repo");
    git(&repo, &["init", "-q"]);
    git(
        &repo,
        &["remote", "add", "origin", "git@github.com:old/name.git"],
    );
    let setup = options(&base.join("data"));
    block_on(init_with(&repo, setup.clone())).unwrap();
    git(
        &repo,
        &["remote", "set-url", "origin", "git@github.com:new/name.git"],
    );
    let relay = block_on(Relay::allowing(&setup.data, setup.keys.clone()));
    let url: RelayUrl = relay.url().parse().unwrap();
    set_relay(&setup, &url).unwrap();
    let mut engine = block_on(Engine::open_with(&repo, setup)).unwrap();

    block_on(engine.sync(Some(Duration::from_secs(30)))).unwrap();

    assert_eq!(
        block_on(engine.origin()).unwrap(),
        Some(origin("github.com", "old", "name"))
    );
    drop(engine);
    fs::remove_dir_all(&base).unwrap();
}
