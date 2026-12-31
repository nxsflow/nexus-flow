//! `nxs factory copies [--refresh | --check]` (RFC 0013, "How a role session reads its rules",
//! "Commands and the seam"; NXS-639). pm, the admin of its sessions' ad-hoc spaces, lists the
//! copies there, writes a new copy of FACTORY, CONFIG, GENESIS and the space's role wherever the
//! newest copy is not the factory space's version, all of a space's copies in one write, and
//! checks every copy against the factory space's text at the copy's version. `--refresh` refuses
//! while the checkout's `factory/` folder holds texts other than the space's, since a session
//! stops reading its files once it holds a copy of FACTORY; `--ignore-files` writes all the same.
//!
//! The device adds pm, pm adds its coder session, and each syncs through the in-process test
//! relay, as in `prime_copies.rs`. Linux only, as `prime_role.rs`.

#![cfg(target_os = "linux")]

mod common;
mod prime_space;

use std::fs;

use common::{block_on, nxs, stdout};
use nexus_flow_facade::testing::ad_hoc::write_copy;
use nexus_flow_facade::SessionId;
use prime_space::Space;
use serde_json::Value;

/// Runs `nxs <args>` on the device in the test repository; it must succeed.
fn device(space: &Space, args: &[&str]) -> Value {
    let out = nxs(&space.base, &space.base.join("repo"), args);
    assert_eq!(out.code, 0, "device nxs {args:?}: {}", stdout(&out));
    serde_json::from_str(&stdout(&out)).unwrap_or_else(|e| panic!("{e}: {}", stdout(&out)))
}

/// The device installs the shipped defaults into the factory space and writes a GENESIS there,
/// which the defaults do not hold, and the device and pm sync.
fn install(space: &Space) {
    device(space, &["factory", "install"]);
    let genesis = space.base.join("genesis.md");
    fs::write(&genesis, "# GENESIS\n\nWhat the product is for.\n").unwrap();
    device(
        space,
        &[
            "factory",
            "edit",
            "genesis",
            "--file",
            genesis.to_str().unwrap(),
            "--why",
            "A test writes GENESIS",
        ],
    );
    device(space, &["sync", "--timeout", "30"]);
    space.ok(Some(&space.pm), &["sync", "--timeout", "30"]);
}

/// Runs `nxs <args>` as pm, which must fail; returns its JSON.
fn pm_fails(space: &Space, args: &[&str]) -> Value {
    let out = space.output(Some(&space.pm), args);
    assert_ne!(out.status.code(), Some(0), "{args:?} succeeded");
    serde_json::from_slice(&out.stdout).unwrap()
}

/// The version of each part the factory space holds, by target, as `nxs factory list` prints it.
fn versions(space: &Space) -> Vec<(String, String)> {
    let listed = space.ok(Some(&space.pm), &["factory", "list"]);
    listed["parts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| {
            (
                p["target"].as_str().unwrap().to_owned(),
                p["version"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

fn version_of(space: &Space, target: &str) -> String {
    versions(space)
        .into_iter()
        .find(|(t, _)| t == target)
        .unwrap_or_else(|| panic!("the factory space holds {target}"))
        .1
}

/// The targets a refresh wrote, ordered bytewise.
fn written(refreshed: &Value) -> Vec<String> {
    let mut targets: Vec<String> = refreshed["written"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| w["target"].as_str().unwrap().to_owned())
        .collect();
    targets.sort();
    targets
}

/// pm and `session` sync, so the session sees what pm wrote.
fn sync(space: &Space, session: &str) {
    space.ok(Some(&space.pm), &["sync", "--timeout", "30"]);
    space.ok(Some(session), &["sync", "--timeout", "30"]);
}

#[test]
fn refresh_refuses_while_the_checkout_s_factory_files_differ_and_ignore_files_writes_anyway() {
    let space = Space::new("factory-copies-files");
    install(&space);
    let coder = space.coder(None);

    let refused = pm_fails(&space, &["factory", "copies", "--refresh"]);
    let listed = space.ok(Some(&space.pm), &["factory", "copies"]);

    assert_eq!(
        refused["error"]["kind"], "factory_files_differ",
        "{refused}"
    );
    let msg = refused["error"]["msg"].as_str().unwrap();
    assert!(msg.contains("factory/FACTORY.md"), "{msg}");
    assert!(msg.contains("factory/GENESIS.md"), "{msg}");
    assert!(msg.contains("factory/roles/coder.md"), "{msg}");
    assert_eq!(
        listed["copies"],
        serde_json::json!([]),
        "nothing written: {listed}"
    );

    let refreshed = space.ok(
        Some(&space.pm),
        &["factory", "copies", "--refresh", "--ignore-files"],
    );
    sync(&space, &coder);
    let prime = space.ok(Some(&coder), &["prime"]);

    assert_eq!(
        written(&refreshed),
        ["config", "factory", "genesis", "role:coder"],
        "{refreshed}"
    );
    assert_eq!(prime["role_source"], "ad_hoc_copy", "{prime}");
}

#[test]
fn refresh_writes_each_role_space_its_copies_and_then_only_what_changed() {
    let space = Space::new("factory-copies-refresh");
    install(&space);
    let coder = space.coder(None);
    // The checkout holds no factory/ folder: nothing differs from the space.
    fs::remove_dir_all(space.base.join("repo/factory")).unwrap();

    let first = space.ok(Some(&space.pm), &["factory", "copies", "--refresh"]);
    let again = space.ok(Some(&space.pm), &["factory", "copies", "--refresh"]);
    sync(&space, &coder);
    let listed = space.ok(Some(&space.pm), &["factory", "copies"]);
    let prime = space.ok(Some(&coder), &["prime"]);

    assert_eq!(
        written(&first),
        ["config", "factory", "genesis", "role:coder"],
        "{first}"
    );
    assert!(first["written"]
        .as_array()
        .unwrap()
        .iter()
        .all(|w| w["role"] == "coder"));
    assert_eq!(written(&again), Vec::<String>::new(), "{again}");
    assert_eq!(listed["copies"].as_array().unwrap().len(), 4, "{listed}");
    assert_eq!(prime["role_source"], "ad_hoc_copy", "{prime}");
    assert_eq!(prime["role_version"], version_of(&space, "role:coder"));
    assert_eq!(prime["config"]["version"], version_of(&space, "config"));

    let text = space.base.join("config.md");
    fs::write(&text, "# Config\n\nChanged on the device.\n").unwrap();
    device(
        &space,
        &[
            "factory",
            "edit",
            "config",
            "--file",
            text.to_str().unwrap(),
            "--why",
            "A test changes CONFIG",
        ],
    );
    device(&space, &["sync", "--timeout", "30"]);
    space.ok(Some(&space.pm), &["sync", "--timeout", "30"]);
    let changed = space.ok(Some(&space.pm), &["factory", "copies", "--refresh"]);
    sync(&space, &coder);
    let prime = space.ok(Some(&coder), &["prime"]);

    assert_eq!(written(&changed), ["config"], "{changed}");
    assert_eq!(
        prime["config"]["text"], "# Config\n\nChanged on the device.\n",
        "{prime}"
    );
}

#[test]
fn check_compares_every_copy_with_the_factory_space_at_its_version() {
    let space = Space::new("factory-copies-check");
    install(&space);
    let coder = space.coder(None);
    fs::remove_dir_all(space.base.join("repo/factory")).unwrap();
    space.ok(Some(&space.pm), &["factory", "copies", "--refresh"]);

    let checked = space.ok(Some(&space.pm), &["factory", "copies", "--check"]);

    assert_eq!(checked["checked"], 4, "{checked}");
    assert_eq!(checked["differences"], serde_json::json!([]), "{checked}");

    // A copy whose body is not the text at its version.
    let listed = space.ok(Some(&space.pm), &["factory", "copies"]);
    let ad_hoc = listed["copies"][0]["space"].as_str().unwrap().to_owned();
    let pm: SessionId = space.pm.parse().unwrap();
    block_on(write_copy(
        &space.pm_data(),
        &pm,
        ad_hoc.parse().unwrap(),
        "config",
        &version_of(&space, "config"),
        "# Config, altered\n",
        "2999-01-01T00:00:00Z",
    ));
    let differs = pm_fails(&space, &["factory", "copies", "--check"]);

    assert_eq!(
        differs["error"]["kind"], "factory_copies_differ",
        "{differs}"
    );
    let msg = differs["error"]["msg"].as_str().unwrap();
    assert!(msg.contains("config"), "{msg}");
    assert!(msg.contains("coder"), "{msg}");
    let _ = coder;
}

/// NXS-637: a session that holds copies proposes against the version of its copy, so a person
/// accepts the proposal without a conflict; a text it holds no copy of is refused.
#[test]
fn a_session_with_copies_proposes_against_its_copy_s_version() {
    let space = Space::new("factory-copies-propose");
    install(&space);
    let coder = space.coder(None);
    fs::remove_dir_all(space.base.join("repo/factory")).unwrap();
    space.ok(Some(&space.pm), &["factory", "copies", "--refresh"]);
    sync(&space, &coder);
    let text = space.base.join("proposed.md");
    fs::write(&text, "# Config\n\nAs the coder proposes it.\n").unwrap();

    let proposed = space.ok(
        Some(&coder),
        &[
            "factory",
            "propose",
            "config",
            "--file",
            text.to_str().unwrap(),
            "--why",
            "The coder proposes a change",
        ],
    );
    let out = space.output(
        Some(&coder),
        &[
            "factory",
            "propose",
            "role:pm",
            "--file",
            text.to_str().unwrap(),
            "--why",
            "Not a text the coder holds",
        ],
    );
    let refused: Value = serde_json::from_slice(&out.stdout).unwrap();

    assert_eq!(
        proposed["base_version"],
        version_of(&space, "config"),
        "{proposed}"
    );
    assert_ne!(out.status.code(), Some(0), "{refused}");
    assert_eq!(
        refused["error"]["kind"], "factory_copy_missing",
        "{refused}"
    );

    space.ok(Some(&coder), &["sync", "--timeout", "30"]);
    device(&space, &["sync", "--timeout", "30"]);
    let key = proposed["key"].as_str().unwrap();
    let accepted = device(&space, &["factory", "accept", key]);
    assert_eq!(accepted["status"], "accepted", "{accepted}");
}

/// pm adds a coder session, as `Space::role_member` does, and returns what `nxs member add`
/// printed, with the session.
fn add_coder(space: &Space) -> (String, Value) {
    let started = space.ok(None, &["session", "start"]);
    let session = started["session"].as_str().unwrap().to_owned();
    let invitation = started["invitation"].as_str().unwrap().to_owned();
    let added = space.ok(
        Some(&space.pm),
        &["member", "add", &invitation, "--role", "coder"],
    );
    space.ok(Some(&space.pm), &["sync", "--timeout", "30"]);
    space.ok(
        Some(&session),
        &["sync", "--relay", &space.url, "--timeout", "30"],
    );
    (session, added)
}

/// The targets of the copies `nxs member add` wrote, ordered bytewise.
fn copied(added: &Value) -> Vec<String> {
    written(&added["copies"])
}

#[test]
fn a_session_pm_adds_gets_its_copies_while_the_checkout_holds_the_space_s_texts() {
    let space = Space::new("factory-copies-at-add");
    install(&space);
    let factory = space.base.join("repo/factory");
    fs::remove_dir_all(&factory).unwrap();
    device(&space, &["factory", "export", factory.to_str().unwrap()]);

    let (coder, added) = add_coder(&space);

    assert_eq!(added["member"].as_str().map(str::len), Some(64), "{added}");
    assert_eq!(
        copied(&added),
        ["config", "factory", "genesis", "role:coder"],
        "{added}"
    );
    let primed = space.ok(Some(&coder), &["prime"]);
    assert_eq!(primed["role_source"], "ad_hoc_copy", "{primed}");
    let refreshed = space.ok(Some(&space.pm), &["factory", "copies", "--refresh"]);
    assert_eq!(written(&refreshed), Vec::<String>::new(), "{refreshed}");
}

#[test]
fn while_the_checkout_s_factory_files_differ_the_session_is_added_and_the_copies_refused() {
    let space = Space::new("factory-copies-at-add-refused");
    install(&space);

    let (_, added) = add_coder(&space);

    assert_eq!(added["member"].as_str().map(str::len), Some(64), "{added}");
    let copies = &added["copies"];
    assert_eq!(copies["error"]["kind"], "factory_files_differ", "{added}");
    assert_eq!(copies["run"], "nxs factory copies --refresh", "{added}");
    let listed = space.ok(Some(&space.pm), &["factory", "copies"]);
    assert_eq!(listed["copies"], serde_json::json!([]), "{listed}");
}
