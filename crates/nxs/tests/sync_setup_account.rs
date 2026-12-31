//! The sync setup writes `[sync] account` into `nexus-flow.toml` (NXS-588), as it writes
//! `[sync] stage`: once the device is in the person's account and the file names no account, it
//! writes that account's identity, from the device's own database, and tells the person to commit
//! the file. A file that names the same account is left as it was. A file that names another
//! account is never overwritten: the setup says so plainly and stops, with the file untouched.

mod common;
#[path = "common/manufaktio.rs"]
mod manufaktio;
#[path = "common/setup.rs"]
mod setup;
#[path = "common/terminal.rs"]
mod terminal;

use std::collections::hash_map::RandomState;
use std::fs;
use std::hash::{BuildHasher, Hasher};

use common::{block_on, json, options, stdout};
use manufaktio::Known;
use nexus_flow_facade::{repository_account, Engine};
use setup::{enter, Fresh};

/// A generated identity, 64 lowercase hex digits, from the standard library's random hash keys.
fn identity() -> String {
    (0..4)
        .map(|_| format!("{:016x}", RandomState::new().build_hasher().finish()))
        .collect()
}

#[test]
fn the_setup_writes_the_account_the_device_is_in_and_says_to_commit_the_file() {
    let f = Fresh::new("setup-account-written");

    let (out, said) = f.in_terminal(&["sync", "--json"], &enter);

    assert_eq!(out.code, 0, "{}\n{said}", stdout(&out));
    let own = block_on(Engine::device_account_with(options(&f.base.join("data"))))
        .unwrap()
        .unwrap();
    assert_eq!(
        repository_account(&f.repo).unwrap(),
        Some(own),
        "{}",
        f.toml()
    );
    assert!(
        said.contains("nexus-flow.toml names your account: commit it"),
        "{said}"
    );
}

#[test]
fn a_second_machine_of_the_same_account_leaves_the_file_as_it_was() {
    let f = Fresh::new("setup-account-same");
    let (out, said) = f.in_terminal(&["sync", "--json"], &enter);
    assert_eq!(out.code, 0, "{}\n{said}", stdout(&out));
    let own = block_on(Engine::device_account_with(options(&f.base.join("data"))))
        .unwrap()
        .unwrap();
    f.fake.state.lock().unwrap().known = Known::Identity(own);
    let second = f.second();
    let before = f.toml();

    let (out, said) = second.in_terminal(&["sync", "--json"], &enter);

    assert_eq!(out.code, 0, "{}\n{said}", stdout(&out));
    assert_eq!(json(&out)["setup"]["joined"], "nxs", "{}", stdout(&out));
    assert_eq!(f.toml(), before);
    assert!(!said.contains("commit it"), "{said}");
}

#[test]
fn the_setup_never_overwrites_another_account_and_says_so() {
    let f = Fresh::new("setup-account-other");
    let file = f.repo.join("nexus-flow.toml");
    let named = format!("{}\n[sync]\naccount = \"{}\"\n", f.toml(), identity());
    fs::write(&file, &named).unwrap();

    let (out, said) = f.in_terminal(&["sync", "--json"], &enter);

    let printed = json(&out);
    assert_eq!(printed["error"]["kind"], "conflict", "{printed}\n{said}");
    let msg = printed["error"]["msg"].as_str().unwrap_or_default();
    assert!(
        msg.contains("another manufakt.io account than the one this project uses"),
        "{msg}"
    );
    assert_eq!(fs::read_to_string(&file).unwrap(), named);
}

#[test]
fn signed_in_with_another_account_the_advised_sign_out_and_sync_with_the_projects_account_set_it_up(
) {
    let f = Fresh::new("setup-account-advice");
    let (out, said) = f.in_terminal(&["sync", "--json"], &enter);
    assert_eq!(out.code, 0, "{}\n{said}", stdout(&out));
    let project = block_on(Engine::device_account_with(options(&f.base.join("data"))))
        .unwrap()
        .unwrap();
    let before = f.toml();
    // The person signs in on the second machine with another account of theirs.
    f.fake.state.lock().unwrap().known = Known::Identity(identity());
    let second = f.second();

    let (out, said) = second.in_terminal(&["sync", "--json"], &enter);

    let printed = json(&out);
    assert_eq!(printed["error"]["kind"], "conflict", "{printed}\n{said}");
    let msg = printed["error"]["msg"].as_str().unwrap_or_default();
    assert!(msg.contains("nxs sign-out, then nxs sync"), "{msg}");
    assert_eq!(f.toml(), before);

    // What the text advises: sign out, and sign in with the project's account on the page.
    let out = second.nxs(&["sign-out", "--json"]);
    assert_eq!(out.code, 0, "{}", stdout(&out));
    f.fake.state.lock().unwrap().known = Known::Identity(project);
    let (out, said) = second.in_terminal(&["sync", "--json"], &enter);

    assert_eq!(out.code, 0, "{}\n{said}", stdout(&out));
    assert_eq!(json(&out)["setup"]["joined"], "nxs", "{}", stdout(&out));
    assert_eq!(f.toml(), before);
}
