//! The space of a checkout whose `nexus-flow.toml` names none, found or created once the device is
//! in the person's account (RFC 0012, "The space, found or created"; NXS-605):
//!
//! - `Engine::open_device_with` opens the device's database on no space, so
//!   `Engine::device_catch_up` brings the account's spaces in without a repository.
//! - `Engine::device_find_space_with` lists the candidates, the repository spaces of the
//!   checkout's origin that the person's account created and the device may write, or else the
//!   spaces of that origin another account created, or nothing.
//! - `Engine::device_join_space_with` names a candidate in a new `nexus-flow.toml` and writes the
//!   files `nxs init` writes outside the space; a space that is no candidate is refused.

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use common::{block_on, options, scratch};
use nexus_flow_facade::{init_with, set_relay, Engine, FoundSpace, Options};
use nexus_flow_store::testing::relay::Relay;

const ORIGIN: &str = "git@github.com:nxsflow/nexus-flow.git";
const WAIT: Duration = Duration::from_secs(30);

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

/// A git checkout at `dir`, with the remote `origin` at `url` when there is one.
fn checkout(dir: &Path, url: Option<&str>) {
    fs::create_dir_all(dir).unwrap();
    git(dir, &["init", "-q"]);
    if let Some(url) = url {
        git(dir, &["remote", "add", "origin", url]);
    }
}

/// The repository space `nexus-flow.toml` names at `repo`.
fn named(repo: &Path) -> String {
    let text = fs::read_to_string(repo.join("nexus-flow.toml")).unwrap();
    let toml: toml::Value = toml::from_str(&text).unwrap();
    toml["space"]["repository"].as_str().unwrap().to_owned()
}

/// A device whose account holds the project's space of [`ORIGIN`], syncing through a relay that
/// allows its account and, once [`Account::allow`] named it, another.
struct Account {
    base: PathBuf,
    repo: PathBuf,
    device: Options,
    relay: Option<Relay>,
    /// The project's space.
    space: String,
}

impl Account {
    fn new(test: &str) -> Account {
        let base = scratch(test);
        let repo = base.join("first");
        checkout(&repo, Some(ORIGIN));
        let device = options(&base.join("first-data"));
        block_on(Engine::device_account_create_with(device.clone())).unwrap();
        let space = block_on(init_with(&repo, device.clone())).unwrap().space;
        let mut account = Account {
            base,
            repo,
            device,
            relay: None,
            space,
        };
        account.allow(&[]);
        account
    }

    /// Starts the relay again, allowing this account and `others`, and syncs the project's space.
    fn allow(&mut self, others: &[&str]) {
        let own = block_on(Engine::device_account_with(self.device.clone()))
            .unwrap()
            .unwrap();
        let mut identities = vec![own.as_str()];
        identities.extend_from_slice(others);
        let relay = Relay::allowing_identities(&identities);
        set_relay(&self.device, &relay.url().parse().unwrap()).unwrap();
        self.relay = Some(relay);
        let mut engine = block_on(Engine::open_with(&self.repo, self.device.clone())).unwrap();
        block_on(engine.sync(Some(WAIT))).unwrap();
    }

    fn relay_url(&self) -> String {
        self.relay.as_ref().unwrap().url()
    }

    /// A checkout of no space yet beside the others, with the remote `origin` at `url`.
    fn checkout(&self, name: &str, url: Option<&str>) -> PathBuf {
        let dir = self.base.join(name);
        checkout(&dir, url);
        dir
    }
}

impl Drop for Account {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

/// Opens `device` on no space, syncing through its relay, and brings its spaces in.
fn caught_up(device: &Options) {
    let mut engine = block_on(Engine::open_device_with(device.clone())).unwrap();
    block_on(engine.device_catch_up(Some(WAIT))).unwrap();
}

#[test]
fn another_checkout_of_the_origin_finds_the_account_s_space() {
    let account = Account::new("space-find-same-device");
    let repo = account.checkout("second", Some("https://github.com/NxsFlow/Nexus-Flow"));

    let found = block_on(Engine::device_find_space_with(
        &repo,
        account.device.clone(),
    ))
    .unwrap();

    let FoundSpace::Candidates(candidates) = found else {
        panic!("one candidate: {found:?}");
    };
    assert_eq!(candidates.len(), 1, "{candidates:?}");
    assert_eq!(candidates[0].space, account.space);
    assert_eq!(
        (candidates[0].org.as_str(), candidates[0].repo.as_str()),
        ("nxsflow", "nexus-flow")
    );
}

#[test]
fn joining_names_the_space_and_writes_what_nxs_init_writes_outside_it() {
    let account = Account::new("space-find-join");
    let repo = account.checkout("second", Some(ORIGIN));

    block_on(Engine::device_join_space_with(
        &repo,
        account.device.clone(),
        &account.space,
    ))
    .unwrap();

    assert_eq!(named(&repo), account.space);
    let agents = fs::read_to_string(repo.join("AGENTS.md")).unwrap();
    assert!(agents.contains("nxs prime"), "{agents}");
    assert!(repo.join("factory/FACTORY.md").exists());
    let engine = block_on(Engine::open_with(&repo, account.device.clone())).unwrap();
    assert!(
        block_on(engine.origin()).unwrap().is_some(),
        "the checkout works in the account's space"
    );
}

#[test]
fn joining_a_space_that_is_no_candidate_is_refused_and_writes_nothing() {
    let account = Account::new("space-find-join-other");
    let repo = account.checkout("second", Some("git@github.com:nxsflow/another.git"));

    let joined = block_on(Engine::device_join_space_with(
        &repo,
        account.device.clone(),
        &account.space,
    ));

    assert!(joined.is_err(), "{joined:?}");
    assert!(!repo.join("nexus-flow.toml").exists());
}

#[test]
fn a_checkout_of_another_origin_or_of_none_finds_nothing() {
    let account = Account::new("space-find-none");
    for (name, url) in [
        ("other", Some("git@github.com:nxsflow/another.git")),
        ("none", None),
    ] {
        let repo = account.checkout(name, url);

        let found = block_on(Engine::device_find_space_with(
            &repo,
            account.device.clone(),
        ))
        .unwrap();

        assert!(matches!(found, FoundSpace::None), "{name}: {found:?}");
    }
}

#[test]
fn two_spaces_of_the_origin_are_two_candidates() {
    let account = Account::new("space-find-two");
    let again = account.checkout("again", Some(ORIGIN));
    block_on(init_with(&again, account.device.clone())).unwrap();
    let repo = account.checkout("third", Some(ORIGIN));

    let found = block_on(Engine::device_find_space_with(
        &repo,
        account.device.clone(),
    ))
    .unwrap();

    let FoundSpace::Candidates(candidates) = found else {
        panic!("two candidates: {found:?}");
    };
    assert_eq!(candidates.len(), 2, "{candidates:?}");
}

#[test]
fn a_second_device_of_the_account_finds_the_space_once_caught_up_without_a_repository() {
    let account = Account::new("space-find-second-device");
    let second = options(&account.base.join("second-data"));
    let requested = block_on(Engine::device_join_request_with(
        &account.repo,
        second.clone(),
    ))
    .unwrap();
    let mut first = block_on(Engine::open_with(&account.repo, account.device.clone())).unwrap();
    let paired = block_on(first.device_pair(&requested.invitation)).unwrap();
    block_on(first.sync(Some(WAIT))).unwrap();
    drop(first);
    block_on(Engine::device_join_complete_with(
        &account.repo,
        second.clone(),
        &paired.answer,
    ))
    .unwrap();
    set_relay(&second, &account.relay_url().parse().unwrap()).unwrap();
    let repo = account.checkout("second", Some(ORIGIN));

    caught_up(&second);
    let found = block_on(Engine::device_find_space_with(&repo, second.clone())).unwrap();

    let FoundSpace::Candidates(candidates) = found else {
        panic!("one candidate: {found:?}");
    };
    assert_eq!(candidates.len(), 1, "{candidates:?}");
    assert_eq!(candidates[0].space, account.space);
}

#[test]
fn a_space_of_the_origin_another_account_created_is_a_teammate_s() {
    let mut account = Account::new("space-find-teammate");
    // A teammate's device, of an account of its own, in a checkout that names a space of its own.
    let teammate = options(&account.base.join("teammate-data"));
    let own = account.checkout("teammate-own", None);
    block_on(Engine::device_account_create_with(teammate.clone())).unwrap();
    block_on(init_with(&own, teammate.clone())).unwrap();
    let identity = block_on(Engine::device_account_with(teammate.clone()))
        .unwrap()
        .unwrap();
    account.allow(&[&identity]);
    let engine = block_on(Engine::open_with(&own, teammate.clone())).unwrap();
    let invitation = block_on(engine.invitation());
    drop(engine);
    let first = block_on(Engine::open_with(&account.repo, account.device.clone())).unwrap();
    block_on(first.member_add(
        &invitation.invitation,
        "developer",
        None,
        None,
        Some(&invitation.fingerprint),
    ))
    .unwrap();
    let mut first = first;
    block_on(first.sync(Some(WAIT))).unwrap();
    drop(first);
    set_relay(&teammate, &account.relay_url().parse().unwrap()).unwrap();
    let repo = account.checkout("teammate-clone", Some(ORIGIN));

    caught_up(&teammate);
    let found = block_on(Engine::device_find_space_with(&repo, teammate.clone())).unwrap();

    let FoundSpace::Teammate(spaces) = found else {
        panic!("a teammate's space: {found:?}");
    };
    assert_eq!(spaces.len(), 1, "{spaces:?}");
    assert_eq!(spaces[0].space, account.space);
}
