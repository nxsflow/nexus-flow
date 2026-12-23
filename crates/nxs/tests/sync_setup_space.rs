//! The sync setup on a machine where `nxs init` never ran (RFC 0012, "The space, found or
//! created"; NXS-605): `nxs init` folds into `nxs sync`. Once the device is in the person's
//! account, the setup joins the account's space of the checkout's origin, or creates the space in
//! the account, and writes `nexus-flow.toml` with the space, the stage and the account.

mod common;
#[path = "common/manufaktio.rs"]
mod manufaktio;
#[path = "common/setup.rs"]
mod setup;
#[path = "common/terminal.rs"]
mod terminal;

use std::path::Path;
use std::process::Command;

use common::{block_on, json, options, stdout};
use manufaktio::Known;
use nexus_flow_facade::Engine;
use setup::{enter, Fresh};

const ORIGIN: &str = "git@github.com:nxsflow/nexus-flow.git";

/// Makes `dir` a checkout whose remote `origin` is `url`.
fn with_origin(dir: &Path, url: &str) {
    for args in [&["init", "-q"][..], &["remote", "add", "origin", url][..]] {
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
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
}

/// The table `[section]` of the `nexus-flow.toml` text `toml`.
fn table(toml: &str, section: &str) -> toml::Value {
    let toml: toml::Value = toml::from_str(toml).unwrap();
    toml[section].clone()
}

#[test]
fn the_first_machine_gets_its_space_created_by_nxs_sync_alone() {
    let f = Fresh::bare("setup-space-created");
    with_origin(&f.repo, ORIGIN);

    let (out, said) = f.in_terminal(&["sync", "--json"], &enter);

    assert_eq!(out.code, 0, "{}\n{said}", stdout(&out));
    let printed = json(&out);
    let space = &printed["setup"]["space"];
    assert_eq!(space["how"], "created", "{printed}");
    assert!(
        said.contains("Created the space nxsflow/nexus-flow in your account"),
        "{said}"
    );
    let toml = f.toml();
    assert_eq!(
        table(&toml, "space")["repository"],
        *space["id"]
            .as_str()
            .map(toml::Value::from)
            .as_ref()
            .unwrap(),
        "{toml}"
    );
    assert_eq!(
        table(&toml, "sync")["stage"].as_str(),
        Some("staging"),
        "{toml}"
    );
    assert!(table(&toml, "sync")["account"].is_str(), "{toml}");
    assert!(printed["member"].is_string(), "the space synced: {printed}");
    assert!(f.repo.join("AGENTS.md").exists());
}

#[test]
fn a_second_machine_without_nxs_init_joins_the_account_s_space() {
    let f = Fresh::new("setup-space-found");
    with_origin(&f.repo, ORIGIN);
    let (out, said) = f.in_terminal(&["sync", "--json"], &enter);
    assert_eq!(out.code, 0, "{}\n{said}", stdout(&out));
    let again = f.nxs(&["sync", "--json"]);
    assert_eq!(again.code, 0, "{}", stdout(&again));
    let identity = block_on(Engine::device_account_with(options(&f.base.join("data"))))
        .unwrap()
        .unwrap();
    f.fake.state.lock().unwrap().known = Known::Identity(identity);
    let into = table(&f.toml(), "space")["repository"]
        .as_str()
        .unwrap()
        .to_owned();
    let second = f.second_bare("clone");
    with_origin(&second.repo, "https://github.com/nxsflow/nexus-flow");

    let (out, said) = second.in_terminal(&["sync", "--json"], &enter);

    assert_eq!(out.code, 0, "{}\n{said}", stdout(&out));
    let printed = json(&out);
    assert_eq!(printed["setup"]["account"], "pair", "{printed}");
    assert_eq!(
        printed["setup"]["space"],
        serde_json::json!({"id": into, "how": "found"}),
        "{printed}"
    );
    assert!(
        said.contains("Joined your account's space nxsflow/nexus-flow"),
        "{said}"
    );
    assert_eq!(
        table(&second.toml(), "space")["repository"].as_str(),
        Some(into.as_str())
    );
}
