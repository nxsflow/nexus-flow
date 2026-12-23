//! `nxs sync` in a checkout whose `nexus-flow.toml` names no space, on a device whose sync is set
//! up (RFC 0012, "The space, found or created"; NXS-605): `nxs init` folds into `nxs sync`. It
//! brings the account's spaces in, joins the account's space of the checkout's origin, shows the
//! spaces in a menu when there are two or more, and otherwise creates the space in the account. A
//! checkout whose origin matches only a teammate's space stops with `conflict`, and nothing is
//! created. The JSON's `setup` holds `space` alone.

mod common;
#[path = "common/terminal.rs"]
mod terminal;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use common::{block_on, json, options, scratch, stderr, stdout};
use nexus_flow_facade::testing::relay::Relay;
use nexus_flow_facade::{init_with, set_relay, Engine};
use nxs::{Outcome, Terminal};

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

/// A device whose sync is set up through a relay of its own, and whose account holds the project's
/// space of [`ORIGIN`].
struct Device {
    base: PathBuf,
    data: PathBuf,
    relay: Relay,
    /// The project's space.
    space: String,
}

impl Device {
    /// The device, with the relay also allowing the accounts of the data directories `others`
    /// names beside it, each created first.
    fn new(test: &str, others: &[&str]) -> Device {
        let base = scratch(test);
        let data = base.join("data");
        let repo = base.join("project");
        checkout(&repo, Some(ORIGIN));
        let device = options(&data);
        block_on(Engine::device_account_create_with(device.clone())).unwrap();
        let space = block_on(init_with(&repo, device.clone())).unwrap().space;
        let mut identities = vec![account(&data)];
        for other in others {
            block_on(Engine::device_account_create_with(options(
                &base.join(other),
            )))
            .unwrap();
            identities.push(account(&base.join(other)));
        }
        let identities: Vec<&str> = identities.iter().map(String::as_str).collect();
        let relay = Relay::allowing_identities(&identities);
        let d = Device {
            base,
            data,
            relay,
            space,
        };
        let synced = d.nxs(&repo, &["sync", "--relay", &d.relay.url(), "--json"]);
        assert_eq!(synced.code, 0, "{}", stdout(&synced));
        d
    }

    /// A checkout beside the project, with the remote `origin` at `url`, of no space yet.
    fn checkout(&self, name: &str, url: Option<&str>) -> PathBuf {
        let dir = self.base.join(name);
        checkout(&dir, url);
        dir
    }

    /// Runs `nxs <args>` in `dir` on this device, without a terminal.
    fn nxs(&self, dir: &Path, args: &[&str]) -> Outcome {
        run(&self.data, dir, args)
    }

    /// Runs `nxs <args>` in `dir` on this device, in a terminal where the person presses Enter at
    /// every question; with everything `nxs` wrote to the terminal.
    fn in_terminal(&self, dir: &Path, args: &[&str]) -> (Outcome, String) {
        let data = self.data.clone();
        terminal::in_terminal(&|_| String::new(), |stdin, out| {
            let argv = std::iter::once("nxs").chain(args.iter().copied());
            let terminal = Terminal::new(true, Some(100), |_| None);
            nxs::run_in_with_io(terminal, argv, dir, || Ok(options(&data)), stdin, out)
        })
    }
}

impl Drop for Device {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

/// Runs `nxs <args>` in `dir` with the data directory `data`, without a terminal.
fn run(data: &Path, dir: &Path, args: &[&str]) -> Outcome {
    let argv = std::iter::once("nxs").chain(args.iter().copied());
    nxs::run(argv, dir, || Ok(options(data)))
}

/// The identity of the account the device of the data directory `data` holds.
fn account(data: &Path) -> String {
    block_on(Engine::device_account_with(options(data)))
        .unwrap()
        .unwrap()
}

#[test]
fn a_checkout_of_the_account_s_origin_joins_its_space() {
    let device = Device::new("sync-space-found", &[]);
    let clone = device.checkout("clone", Some("https://github.com/NxsFlow/Nexus-Flow"));

    let out = device.nxs(&clone, &["sync", "--json"]);

    assert_eq!(out.code, 0, "{}", stdout(&out));
    let printed = json(&out);
    assert_eq!(
        printed["setup"],
        serde_json::json!({"space": {"id": device.space, "how": "found"}}),
        "{printed}"
    );
    assert!(printed["member"].is_string(), "{printed}");
    assert_eq!(named(&clone), device.space);
    let said = stderr(&out);
    assert!(
        said.contains("Joined your account's space nxsflow/nexus-flow"),
        "{said}"
    );
    assert!(
        said.contains("nexus-flow.toml names it: commit it"),
        "{said}"
    );
    let agents = fs::read_to_string(clone.join("AGENTS.md")).unwrap();
    assert!(agents.contains("nxs prime"), "{agents}");

    let again = device.nxs(&clone, &["sync", "--json"]);

    assert_eq!(again.code, 0, "{}", stdout(&again));
    assert!(json(&again).get("setup").is_none(), "{}", stdout(&again));
}

#[test]
fn a_checkout_of_another_origin_gets_its_space_created_in_the_account() {
    let device = Device::new("sync-space-created", &[]);
    let clone = device.checkout("another", Some("git@github.com:nxsflow/another.git"));

    let (out, said) = device.in_terminal(&clone, &["sync", "--json"]);

    assert_eq!(out.code, 0, "{}\n{said}", stdout(&out));
    let printed = json(&out);
    assert_eq!(printed["setup"]["space"]["how"], "created", "{printed}");
    let id = printed["setup"]["space"]["id"].as_str().unwrap().to_owned();
    assert_ne!(id, device.space);
    assert_eq!(named(&clone), id);
    assert!(
        said.contains("Created the space nxsflow/another in your account"),
        "{said}"
    );
    assert!(
        said.contains("nexus-flow.toml names it: commit it"),
        "{said}"
    );
    assert!(clone.join("factory/GENESIS.md").exists());
    let engine = block_on(Engine::open_with(&clone, options(&device.data))).unwrap();
    let origin = block_on(engine.origin())
        .unwrap()
        .expect("the space has an origin");
    assert_eq!(origin.repo, "another");
}

#[test]
fn a_checkout_without_an_origin_gets_a_space_named_by_its_id() {
    let device = Device::new("sync-space-no-origin", &[]);
    let clone = device.checkout("plain", None);

    let out = device.nxs(&clone, &["sync", "--json"]);

    assert_eq!(out.code, 0, "{}", stdout(&out));
    let printed = json(&out);
    assert_eq!(printed["setup"]["space"]["how"], "created", "{printed}");
    let id = printed["setup"]["space"]["id"].as_str().unwrap().to_owned();
    let short: String = id.chars().take(8).collect();
    let said = stderr(&out);
    assert!(
        said.contains(&format!("Created the space {short} in your account")),
        "{said}"
    );
    assert!(said.contains("no origin"), "{said}");
}

#[test]
fn two_spaces_of_the_origin_need_a_terminal_to_choose_one() {
    let device = Device::new("sync-space-two", &[]);
    let again = device.checkout("again", Some(ORIGIN));
    let init = device.nxs(&again, &["init"]);
    assert_eq!(init.code, 0, "{}", stdout(&init));
    let clone = device.checkout("clone", Some(ORIGIN));

    let out = device.nxs(&clone, &["sync", "--json"]);

    assert_eq!(
        json(&out)["error"]["kind"],
        "terminal_required",
        "{}",
        stdout(&out)
    );
    assert!(!clone.join("nexus-flow.toml").exists());

    let (out, said) = device.in_terminal(&clone, &["sync", "--json"]);

    assert_eq!(out.code, 0, "{}\n{said}", stdout(&out));
    assert!(said.contains("nxsflow/nexus-flow"), "{said}");
    let printed = json(&out);
    assert_eq!(printed["setup"]["space"]["how"], "found", "{printed}");
    assert_eq!(
        named(&clone),
        printed["setup"]["space"]["id"].as_str().unwrap()
    );
}

#[test]
fn a_checkout_whose_origin_matches_only_a_teammate_s_space_stops_with_conflict() {
    let device = Device::new("sync-space-teammate", &["teammate"]);
    let teammate = device.base.join("teammate");
    let own = device.checkout("teammate-own", None);
    let init = run(&teammate, &own, &["init"]);
    assert_eq!(init.code, 0, "{}", stdout(&init));
    let engine = block_on(Engine::open_with(&own, options(&teammate))).unwrap();
    let invitation = block_on(engine.invitation());
    drop(engine);
    let project = device.base.join("project");
    let added = device.nxs(
        &project,
        &[
            "member",
            "add",
            &invitation.invitation,
            "--role",
            "developer",
            "--fingerprint",
            &invitation.fingerprint,
        ],
    );
    assert_eq!(added.code, 0, "{}", stdout(&added));
    let synced = device.nxs(&project, &["sync", "--json"]);
    assert_eq!(synced.code, 0, "{}", stdout(&synced));
    set_relay(&options(&teammate), &device.relay.url().parse().unwrap()).unwrap();
    let mut engine = block_on(Engine::open_with(&own, options(&teammate))).unwrap();
    block_on(engine.sync(Some(WAIT))).unwrap();
    drop(engine);
    let clone = device.checkout("teammate-clone", Some(ORIGIN));

    let out = run(&teammate, &clone, &["sync", "--json"]);

    let printed = json(&out);
    assert_eq!(printed["error"]["kind"], "conflict", "{printed}");
    let msg = printed["error"]["msg"].as_str().unwrap();
    assert!(msg.contains("nxsflow/nexus-flow"), "{msg}");
    assert!(
        !clone.join("nexus-flow.toml").exists(),
        "nothing was created"
    );
}
