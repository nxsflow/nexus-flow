//! A checkout whose committed `nexus-flow.toml` names the project's space, on a machine that never
//! held it (RFC 0012, "When the device already holds an account", "The space, found or created";
//! NXS-670). `nxs init` there draws an account of the device's own but creates no space, and says
//! that this device does not hold the space yet. The sync setup moves no space then: only a space
//! `nxs init` created on this device moves. When the account the device joins holds the named
//! space, the device syncs it; when it does not, the setup stops with `conflict`, and
//! `nexus-flow.toml` keeps the id it names. With and without `nxs init` before the setup.

mod common;
#[path = "common/manufaktio.rs"]
mod manufaktio;
#[path = "common/setup.rs"]
mod setup;
#[path = "common/terminal.rs"]
mod terminal;

use std::fs;

use common::{block_on, json, options, stdout};
use manufaktio::Known;
use nexus_flow_facade::Engine;
use setup::{enter, Fresh, Second};

/// The first machine set up, with the browser paired into its account, which the backend knows as
/// the person's; that account's identity.
fn first_machine(test: &str) -> (Fresh, String) {
    let f = Fresh::new(test);
    let (out, said) = f.in_terminal(&["sync", "--json"], &enter);
    assert_eq!(out.code, 0, "{}\n{said}", stdout(&out));
    let identity = block_on(Engine::device_account_with(options(&f.base.join("data"))))
        .unwrap()
        .unwrap();
    f.fake.state.lock().unwrap().known = Known::Identity(identity.clone());
    (f, identity)
}

/// A machine beside the first, with a data directory `data` of its own, on the checkout `repo`.
fn machine(f: &Fresh, data: &str, repo: &str) -> Second {
    let mut second = f.second();
    second.data = f.base.join(data);
    second.repo = f.base.join(repo);
    fs::create_dir_all(&second.repo).unwrap();
    second
}

/// A checkout `repo` whose `nexus-flow.toml` names a space of another account than the person's:
/// one an unrelated machine's `nxs init` created.
fn foreign_checkout(f: &Fresh, repo: &str) {
    let other = machine(f, "data-other", repo);
    let init = other.nxs(&["init"]);
    assert_eq!(init.code, 0, "{}", stdout(&init));
}

/// The repository space `nexus-flow.toml` names on `machine`.
fn named(machine: &Second) -> String {
    let toml: toml::Value = toml::from_str(&machine.toml()).unwrap();
    toml["space"]["repository"].as_str().unwrap().to_owned()
}

/// `nxs init` on `machine`, which must succeed.
fn init(machine: &Second) {
    let init = machine.nxs(&["init"]);
    assert_eq!(init.code, 0, "{}", stdout(&init));
}

fn syncs_the_named_space(f: &Fresh, identity: &str, with_init: bool) {
    let second = machine(f, "data2", "repo");
    let old = named(&second);
    if with_init {
        init(&second);
    }

    let (out, said) = second.in_terminal(&["sync", "--json"], &enter);

    assert_eq!(out.code, 0, "{}\n{said}", stdout(&out));
    let printed = json(&out);
    assert_eq!(printed["setup"]["account"], "pair", "{printed}");
    assert_eq!(
        printed["setup"]["rehomed"],
        serde_json::json!([]),
        "{printed}"
    );
    assert_eq!(named(&second), old, "nexus-flow.toml keeps its id");
    assert!(!said.contains("moved into your account"), "{said}");
    let joined = block_on(Engine::device_account_with(options(&second.data))).unwrap();
    assert_eq!(joined.as_deref(), Some(identity));
    let members = second.nxs(&["member", "list", "--json"]);
    assert_eq!(
        members.code,
        0,
        "the named space synced: {}",
        stdout(&members)
    );
}

fn stops_with_conflict(f: &Fresh, with_init: bool) {
    foreign_checkout(f, "repo3");
    let third = machine(f, "data3", "repo3");
    let old = named(&third);
    if with_init {
        init(&third);
    }

    let (out, said) = third.in_terminal(&["sync", "--json"], &enter);

    let printed = json(&out);
    assert_eq!(
        printed["error"]["kind"],
        "conflict",
        "{}\n{said}",
        stdout(&out)
    );
    let message = printed["error"]["msg"].as_str().unwrap();
    assert!(
        message.contains("does not hold the project's space")
            && message.contains("kept that space id in nexus-flow.toml"),
        "{message}"
    );
    assert_eq!(named(&third), old, "nexus-flow.toml keeps its id");
    assert!(!said.contains("moved into your account"), "{said}");
}

#[test]
fn after_init_a_device_joining_the_account_that_holds_the_space_syncs_it() {
    let (f, identity) = first_machine("named-held-init");
    syncs_the_named_space(&f, &identity, true);
}

#[test]
fn without_init_a_device_joining_the_account_that_holds_the_space_syncs_it() {
    let (f, identity) = first_machine("named-held-bare");
    syncs_the_named_space(&f, &identity, false);
}

#[test]
fn after_init_a_device_joining_an_account_without_the_space_stops_with_conflict() {
    let (f, _) = first_machine("named-foreign-init");
    stops_with_conflict(&f, true);
}

#[test]
fn without_init_a_device_joining_an_account_without_the_space_stops_with_conflict() {
    let (f, _) = first_machine("named-foreign-bare");
    stops_with_conflict(&f, false);
}

#[test]
fn init_says_this_device_does_not_hold_the_named_space_yet() {
    let (f, _) = first_machine("named-init-says");
    let second = machine(&f, "data2", "repo");

    let printed = second.nxs(&["init", "--json"]);
    let md = second.nxs(&["init", "--md"]);
    let (out, said) = second.in_terminal(&["init"], &enter);
    let said = format!("{}{said}", stdout(&out));

    assert_eq!(json(&printed)["created"], false, "{}", stdout(&printed));
    assert_eq!(json(&printed)["held"], false, "{}", stdout(&printed));
    assert!(
        stdout(&md).contains("which this device does not hold yet; `nxs sync` gets it"),
        "{}",
        stdout(&md)
    );
    assert!(said.contains("this device does not hold it yet"), "{said}");
    assert!(!said.contains("already in nexus-flow.toml"), "{said}");
    let first = f.nxs(&["init", "--json"]);
    assert_eq!(json(&first)["held"], true, "{}", stdout(&first));
}

/// A machine on which the backend knows no account for the person, whose checkout's
/// `nexus-flow.toml` names a space of another account: the device creates the person's account
/// itself, which cannot hold that space.
fn creates_the_account(test: &str, with_init: bool) {
    let f = Fresh::bare(test);
    let other = {
        let mut other = f.second();
        other.data = f.base.join("data-other");
        other
    };
    let init_other = other.nxs(&["init"]);
    assert_eq!(init_other.code, 0, "{}", stdout(&init_other));
    let named =
        |toml: &str| toml::from_str::<toml::Value>(toml).unwrap()["space"]["repository"].clone();
    let before = named(&f.toml());
    if with_init {
        let init = f.nxs(&["init"]);
        assert_eq!(init.code, 0, "{}", stdout(&init));
    }

    let (out, said) = f.in_terminal(&["sync", "--json"], &enter);

    let printed = json(&out);
    assert_eq!(
        printed["error"]["kind"],
        "conflict",
        "{}\n{said}",
        stdout(&out)
    );
    let message = printed["error"]["msg"].as_str().unwrap();
    assert!(
        message.contains("does not hold the project's space")
            && message.contains("kept that space id in nexus-flow.toml"),
        "{message}"
    );
    assert_eq!(named(&f.toml()), before, "nexus-flow.toml keeps its id");
}

#[test]
fn after_init_a_device_creating_the_account_stops_with_conflict() {
    creates_the_account("named-created-init", true);
}

#[test]
fn without_init_a_device_creating_the_account_stops_with_conflict() {
    creates_the_account("named-created-bare", false);
}
