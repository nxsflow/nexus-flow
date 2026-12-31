//! The errors of a pm session that is not paired yet (NXS-695): such a session holds no space, so
//! `no_workspace` (no `nexus-flow.toml`) and the `validation` error "does not hold the space …
//! yet" name `nxs session request-pairing` as the next step and `nxs sync` after it, instead of
//! `nxs sync` or `nxs init`. On a person's device both texts stay as they were, and the codes never
//! change.
//!
//! The session runs the `nxs` binary in a process of its own, with `NXS_SESSION` and
//! `NXS_DATA_DIR` set and D-Bus pointed at nothing, as a cloud container has no key store; Linux
//! only, for that reason. The device runs in this process with its keys in a file.

#![cfg(target_os = "linux")]

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use common::{json, nxs, scratch};
use serde_json::Value;

/// A space id that no database of these tests holds.
const UNHELD: &str = "5a5bab0a38dab02669e82c288bee4211";

/// Writes a `nexus-flow.toml` into `repo` that names the space [`UNHELD`].
fn name_unheld_space(repo: &Path) {
    fs::write(
        repo.join("nexus-flow.toml"),
        format!("format = 1\n\n[space]\nrepository = \"{UNHELD}\"\n"),
    )
    .unwrap();
}

/// Runs the `nxs` binary in `repo` with the data directory `data`, as the session `session` when
/// one is given, and returns its stdout as JSON.
fn binary(repo: &Path, data: &Path, session: Option<&str>, args: &[&str]) -> Value {
    let mut command = Command::new(env!("CARGO_BIN_EXE_nxs"));
    command
        .args(args)
        .arg("--json")
        .current_dir(repo)
        .env("NXS_DATA_DIR", data)
        .env(
            "DBUS_SESSION_BUS_ADDRESS",
            "unix:path=/nonexistent/nxs-test-bus",
        )
        .env_remove("NXS_SESSION");
    if let Some(session) = session {
        command.env("NXS_SESSION", session);
    }
    let out = command.output().expect("run nxs");
    serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
        panic!(
            "nxs {args:?} prints JSON ({e}): {}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
    })
}

/// A checkout and pm's session in it, started for pairing and not paired.
fn unpaired(test: &str) -> (PathBuf, PathBuf, String) {
    let base = scratch(test);
    let repo = base.join("repo");
    let data = base.join("pm-data");
    let started = binary(
        &repo,
        &data,
        None,
        &["session", "start", "--role", "pm", "--pairing"],
    );
    let session = started["session"]
        .as_str()
        .unwrap_or_else(|| panic!("a session: {started}"))
        .to_owned();
    (repo, data, session)
}

/// Checks that `error` keeps `kind` and sends an unpaired session to request its pairing first.
fn points_to_request_pairing(error: &Value, kind: &str) {
    assert_eq!(error["error"]["kind"], kind, "{error}");
    let msg = error["error"]["msg"].as_str().unwrap();
    assert!(msg.contains("not paired yet"), "{msg}");
    assert!(msg.contains("nxs session request-pairing"), "{msg}");
    assert!(msg.contains("then nxs sync"), "{msg}");
    assert!(!msg.contains("nxs init"), "{msg}");
    assert!(!msg.contains("nxs sync first"), "{msg}");
    let request = msg.find("nxs session request-pairing").unwrap();
    let sync = msg.find("then nxs sync").unwrap();
    assert!(
        request < sync,
        "request-pairing comes before nxs sync: {msg}"
    );
}

#[test]
fn an_unpaired_session_without_nexus_flow_toml_is_told_to_request_its_pairing() {
    let (repo, data, session) = unpaired("unpaired-no-workspace");

    let error = binary(&repo, &data, Some(&session), &["prime"]);

    points_to_request_pairing(&error, "no_workspace");
}

#[test]
fn an_unpaired_session_whose_space_it_does_not_hold_is_told_to_request_its_pairing() {
    let (repo, data, session) = unpaired("unpaired-not-held");
    name_unheld_space(&repo);

    let error = binary(&repo, &data, Some(&session), &["prime"]);

    points_to_request_pairing(&error, "validation");
}

#[test]
fn a_device_without_nexus_flow_toml_keeps_its_text() {
    let base = scratch("unpaired-device-no-workspace");
    let repo = base.join("repo");

    let error = json(&nxs(&base, &repo, &["prime", "--json"]));

    assert_eq!(error["error"]["kind"], "no_workspace", "{error}");
    assert_eq!(
        error["error"]["msg"],
        format!(
            "no nexus-flow.toml in {} or any folder above it; run nxs sync at the repository's root to find or create its space, or nxs init to work without a relay",
            repo.display()
        )
    );
}

#[test]
fn a_device_that_does_not_hold_the_space_keeps_its_text() {
    let base = scratch("unpaired-device-not-held");
    let elsewhere = base.join("elsewhere");
    fs::create_dir_all(&elsewhere).unwrap();
    // The device's database exists, and holds a space of another checkout only.
    let init = nxs(&base, &elsewhere, &["init", "--json"]);
    assert_eq!(init.code, 0, "{}", common::stdout(&init));
    let repo = base.join("repo");
    name_unheld_space(&repo);

    let error = json(&nxs(&base, &repo, &["prime", "--json"]));

    assert_eq!(error["error"]["kind"], "validation", "{error}");
    assert_eq!(
        error["error"]["msg"],
        format!("this device does not hold the space {UNHELD} yet; sync it with nxs sync first")
    );
}
