//! NXS-195: v1's sync, background service and relay (`nxs-sync`, `nxs-service`, `nxs-server` with
//! its `nxf-relay` binary) are gone from v2 (RFC 0001, "Sync" and "What becomes of v1's crates").
//! No workspace crate is one of them or depends on one, read from `cargo metadata`, and no workflow
//! builds or tests them. NXS-354 adds the rest of v1's crates that the move does not read with.

use std::path::Path;

use crate::metadata::read_metadata;

const RETIRED: &[&str] = &["nxs-sync", "nxs-service", "nxs-server"];

/// The jobs that ran the relay's backends alone.
const RETIRED_JOBS: &[&str] = &[
    "postgres-parity",
    "postgres-tls",
    "dynamodb-local",
    "relay-install-dynamodb",
];

fn root() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/.."))
}

#[test]
fn no_workspace_crate_is_or_depends_on_v1s_sync_service_or_relay() {
    let metadata = read_metadata(root()).unwrap();
    let mut found = Vec::new();
    for package in &metadata.packages {
        if RETIRED.contains(&package.name.as_str()) {
            found.push(format!("the workspace holds {}", package.name));
        }
        for dep in &package.dependencies {
            if RETIRED.contains(&dep.name.as_str()) {
                found.push(format!("{} depends on {}", package.name, dep.name));
            }
        }
    }
    assert!(found.is_empty(), "{found:#?}");
}

#[test]
fn no_workflow_runs_a_relay_job_or_names_a_retired_crate() {
    let dir = root().join(".github/workflows");
    let mut found = Vec::new();
    for entry in std::fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        let text = std::fs::read_to_string(&path).unwrap();
        let file = path.file_name().unwrap().to_string_lossy().to_string();
        let workflow: serde_yaml::Value = serde_yaml::from_str(&text).unwrap();
        if let Some(jobs) = workflow["jobs"].as_mapping() {
            for id in jobs.keys().filter_map(|k| k.as_str()) {
                if RETIRED_JOBS.contains(&id) {
                    found.push(format!("{file}: job {id}"));
                }
            }
        }
        for name in RETIRED
            .iter()
            .copied()
            .chain(["--bin nxf-relay", "crates/server"])
        {
            if text.contains(name) {
                found.push(format!("{file}: names {name}"));
            }
        }
    }
    assert!(found.is_empty(), "{found:#?}");
}

/// NXS-354: the rest of v1's crates that `nxs migrate` does not read with (RFC 0001, "What becomes
/// of v1's crates"; the owner's answer (a) in NXS-208). `nexus-memory` stays as the library the
/// move links, without its `nxm` surface, so it links none of these either.
const RETIRED_AT_CUT_OVER: &[&str] = &[
    "nxs-init",
    "nxs-ui",
    "nxs-guide",
    "nexus-run-contracts",
    "nexus-run-engine",
    "nexus-run-host",
    "nexus-run-session-claude",
    "nexus-run-store-sqlite",
];

/// What the workflows ran for those crates alone: the run engine's determinism script, the `nxm`
/// verb-seam step, the Node sidecar's directory.
const RETIRED_AT_CUT_OVER_IN_WORKFLOWS: &[&str] = &[
    "nexus-run-",
    "run-engine-determinism",
    "--test verb_seam",
    "agent-sidecar",
];

#[test]
fn no_workspace_crate_is_or_depends_on_a_v1_crate_retired_at_the_cut_over() {
    let metadata = read_metadata(root()).unwrap();
    let mut found = Vec::new();
    for package in &metadata.packages {
        if RETIRED_AT_CUT_OVER.contains(&package.name.as_str()) {
            found.push(format!("the workspace holds {}", package.name));
        }
        for dep in &package.dependencies {
            if RETIRED_AT_CUT_OVER.contains(&dep.name.as_str()) {
                found.push(format!("{} depends on {}", package.name, dep.name));
            }
        }
    }
    assert!(found.is_empty(), "{found:#?}");
}

#[test]
fn the_node_sidecar_has_left_the_repository() {
    assert!(!root().join("agent-sidecar").exists());
}

#[test]
fn no_workflow_names_what_served_the_crates_retired_at_the_cut_over() {
    let dir = root().join(".github/workflows");
    let mut found = Vec::new();
    for entry in std::fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        let text = std::fs::read_to_string(&path).unwrap();
        let file = path.file_name().unwrap().to_string_lossy().to_string();
        for name in RETIRED_AT_CUT_OVER_IN_WORKFLOWS {
            if text.contains(name) {
                found.push(format!("{file}: names {name}"));
            }
        }
    }
    assert!(found.is_empty(), "{found:#?}");
}
