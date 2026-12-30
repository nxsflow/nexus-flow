//! A role session reads its rules from the copies pm writes into its role's ad-hoc space (RFC
//! 0013, "How a role session reads its rules", "`nxs prime`"; NXS-638): once that space holds a
//! copy of FACTORY, the role, FACTORY, CONFIG and GENESIS come from the copies, each the newest of
//! its target by `copiedAt`, with `role_source` and `source` `ad_hoc_copy` and the copy's version.
//! A part without a copy is reported as missing. Without copies, the session reads its files as
//! before.
//!
//! The device adds pm, pm adds its coder session, and each syncs through the in-process test
//! relay, as in `prime_role.rs`. pm writes the copies through the store's test helper, as
//! `nxs factory copies --refresh` will (NXS-639). Linux only, as `prime_role.rs`.

#![cfg(target_os = "linux")]

mod common;
mod prime_space;

use common::block_on;
use nexus_flow_facade::testing::ad_hoc::{ad_hoc_spaces, write_copy};
use nexus_flow_facade::SessionId;
use prime_space::Space;

/// pm writes a copy of `target` into the ad-hoc space of `session`, then pm and the session sync.
fn copy(space: &Space, session: &str, target: &str, version: &str, body: &str, at: &str) {
    let id: SessionId = session.parse().unwrap();
    let held = block_on(ad_hoc_spaces(&space.pm_data(), &id));
    assert_eq!(held.len(), 1, "{held:?}");
    let pm: SessionId = space.pm.parse().unwrap();
    block_on(write_copy(
        &space.pm_data(),
        &pm,
        held[0].space,
        target,
        version,
        body,
        at,
    ));
    space.ok(Some(&space.pm), &["sync", "--timeout", "30"]);
    space.ok(Some(session), &["sync", "--timeout", "30"]);
}

#[test]
fn a_role_session_reads_the_newest_copy_of_each_part_from_its_ad_hoc_space() {
    let space = Space::new("prime-copies");
    let coder = space.coder(None);
    let role = "---\nprime:\n  goals: none\n---\n\n# Role: coder, as pm copied it\n";
    copy(
        &space,
        &coder,
        "factory",
        "f-new",
        "# FACTORY, newer\n",
        "2026-12-30T10:00:00Z",
    );
    copy(
        &space,
        &coder,
        "factory",
        "f-old",
        "# FACTORY, older\n",
        "2026-12-30T09:00:00Z",
    );
    copy(
        &space,
        &coder,
        "config",
        "c-1",
        "# CONFIG, copied\n",
        "2026-12-30T09:00:00Z",
    );
    copy(
        &space,
        &coder,
        "genesis",
        "g-1",
        "# GENESIS, copied\n",
        "2026-12-30T09:00:00Z",
    );
    copy(
        &space,
        &coder,
        "role:coder",
        "r-1",
        role,
        "2026-12-30T09:00:00Z",
    );

    let prime = space.ok(Some(&coder), &["prime"]);
    let md = space.read(Some(&coder), &["prime", "--md"]);

    assert_eq!(prime["role_source"], "ad_hoc_copy", "{prime}");
    assert_eq!(prime["role_version"], "r-1");
    assert_eq!(prime["role_text"], "# Role: coder, as pm copied it\n");
    assert!(
        prime.get("goals").is_none(),
        "the copy's prime block holds: {prime}"
    );
    for (part, version, text) in [
        ("factory", "f-new", "# FACTORY, newer\n"),
        ("config", "c-1", "# CONFIG, copied\n"),
        ("genesis", "g-1", "# GENESIS, copied\n"),
    ] {
        assert_eq!(prime[part]["source"], "ad_hoc_copy", "{part}: {prime}");
        assert_eq!(prime[part]["version"], version, "{part}: {prime}");
        assert_eq!(prime[part]["text"], text, "{part}: {prime}");
        assert!(prime[part].get("path").is_none(), "{part}: {prime}");
    }
    assert!(md.contains("- role_source: ad_hoc_copy\n"), "{md}");
    assert!(md.contains("# Factory\n\n# FACTORY, newer\n"), "{md}");
}

#[test]
fn a_part_or_role_without_a_copy_is_missing_and_prime_exits_zero() {
    let space = Space::new("prime-copies-missing");
    let coder = space.coder(None);
    copy(
        &space,
        &coder,
        "factory",
        "f-1",
        "# FACTORY\n",
        "2026-12-30T09:00:00Z",
    );

    let prime = space.ok(Some(&coder), &["prime"]);
    let md = space.read(Some(&coder), &["prime", "--md"]);

    assert_eq!(prime["role_source"], "ad_hoc_copy", "{prime}");
    assert_eq!(prime["role_error"]["code"], "role_missing", "{prime}");
    assert_eq!(
        prime["role_error"]["message"],
        "the ad-hoc space holds no copy of the role coder"
    );
    assert_eq!(prime["config"]["source"], "ad_hoc_copy", "{prime}");
    assert!(prime["config"]["text"].is_null(), "{prime}");
    assert!(
        md.contains("# Config\n\nThe ad-hoc space holds no copy of config.\n"),
        "{md}"
    );
}

#[test]
fn without_a_copy_of_factory_a_role_session_reads_its_files() {
    let space = Space::new("prime-copies-none");
    let coder = space.coder(None);
    copy(
        &space,
        &coder,
        "config",
        "c-1",
        "# CONFIG, copied\n",
        "2026-12-30T09:00:00Z",
    );

    let prime = space.ok(Some(&coder), &["prime"]);

    assert_eq!(prime["role_source"], "files", "{prime}");
    assert_eq!(prime["config"]["source"], "files", "{prime}");
}

#[test]
fn factory_show_in_a_role_session_reads_the_newest_copy_and_reports_a_missing_one() {
    let space = Space::new("prime-copies-show");
    let coder = space.coder(None);
    copy(
        &space,
        &coder,
        "factory",
        "f-new",
        "# FACTORY, newer\n",
        "2026-12-30T10:00:00Z",
    );
    copy(
        &space,
        &coder,
        "factory",
        "f-old",
        "# FACTORY, older\n",
        "2026-12-30T09:00:00Z",
    );

    let shown = space.ok(Some(&coder), &["factory", "show", "factory"]);
    let md = space.read(Some(&coder), &["factory", "show", "factory", "--md"]);
    let failed = |args: &[&str]| -> serde_json::Value {
        let out = space.output(Some(&coder), args);
        assert_ne!(out.status.code(), Some(0), "{args:?}");
        serde_json::from_slice(&out.stdout).unwrap()
    };
    let missing = failed(&["factory", "show", "config"]);
    let earlier = failed(&["factory", "show", "factory", "--at", "f-old"]);

    assert_eq!(shown["source"], "ad_hoc_copy", "{shown}");
    assert_eq!(shown["version"], "f-new", "{shown}");
    assert_eq!(shown["markdown"], "# FACTORY, newer\n", "{shown}");
    assert_eq!(md, "# FACTORY, newer\n");
    assert_eq!(
        missing["error"]["kind"], "factory_copy_missing",
        "{missing}"
    );
    assert_eq!(
        earlier["error"]["kind"], "factory_version_missing",
        "a copy holds no history: {earlier}"
    );
}
