//! What NXS-410 asks of the CI workflows, read from the files GitHub runs: a push run skips every
//! job on a tree a green, full pull_request run already tested (A), the hosted macOS lane runs once
//! per change (C), the small pull-request checks are one job (D), and a docs-only change skips the
//! long jobs at job level (E). NXS-436 retires v1's root feed and the check that read it.

use std::path::{Path, PathBuf};

use serde_yaml::Value;

fn workflows() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../.github/workflows")
}

fn workflow(file: &str) -> Value {
    let path = workflows().join(file);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path:?}: {e}"));
    serde_yaml::from_str(&text).unwrap()
}

fn ci() -> Value {
    workflow("ci.yml")
}

fn text(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_string()
}

fn job_ids(wf: &Value) -> Vec<String> {
    wf["jobs"].as_mapping().unwrap().keys().map(text).collect()
}

fn needs(job: &Value) -> Vec<String> {
    match &job["needs"] {
        Value::String(s) => vec![s.clone()],
        Value::Sequence(seq) => seq.iter().map(text).collect(),
        _ => vec![],
    }
}

fn steps(job: &Value) -> Vec<Value> {
    job["steps"].as_sequence().cloned().unwrap_or_default()
}

fn step_with_id(job: &Value, id: &str) -> Option<(usize, Value)> {
    steps(job)
        .into_iter()
        .enumerate()
        .find(|(_, s)| text(&s["id"]) == id)
}

const PROVEN: &str = "needs.lint.outputs.proven != 'true'";
const DOCS_ONLY: &str = "needs.lint.outputs.docs_only != 'true'";

/// The jobs a docs-only change skips at job level (E). `quality-gates` keeps its own docs-only
/// step: it is a required check, and it says by name what it did not run.
const LONG_JOBS: &[&str] = &["macos-tests"];

/// The self-hosted Mac's clippy: no billed minutes, and the only gate that lints the macOS code.
const RUNS_ON_A_PROVEN_PUSH: &str = "platform-gates-macos";

// ---- A: a push run on a proven tree does no work ------------------------------------------------

#[test]
fn lint_proves_a_push_first_and_then_skips_its_own_work() {
    let ci = ci();
    let lint = &ci["jobs"]["lint"];
    let (at, proof) = step_with_id(lint, "proof").expect("lint has a step with id `proof`");
    assert_eq!(at, 1, "the proof runs right after the checkout");
    assert!(
        text(&proof["run"]).contains(".github/scripts/proven-tree.sh decide"),
        "{proof:?}"
    );
    assert!(
        text(&proof["if"]).contains("github.event_name == 'push'"),
        "only a push is proven: {proof:?}"
    );
    for step in steps(lint).iter().skip(at + 1) {
        assert!(
            text(&step["if"]).contains("steps.proof.outputs.proven != 'true'"),
            "lint step {:?} runs on a proven push",
            step.get("name").or(step.get("uses"))
        );
    }
    assert_eq!(
        text(&lint["outputs"]["proven"]),
        "${{ steps.proof.outputs.proven }}"
    );
    let perms = &lint["permissions"];
    assert_eq!(text(&perms["contents"]), "read");
    assert_eq!(
        text(&perms["actions"]),
        "read",
        "the proof lists artifacts and runs"
    );
    assert_eq!(
        text(&perms["pull-requests"]),
        "read",
        "the proof asks which PR a commit belongs to"
    );
}

#[test]
fn every_other_job_needs_lint_and_skips_a_proven_push() {
    let ci = ci();
    for id in job_ids(&ci) {
        if id == "lint" || id == RUNS_ON_A_PROVEN_PUSH {
            continue;
        }
        let job = &ci["jobs"][id.as_str()];
        assert!(
            needs(job).contains(&"lint".to_string()),
            "{id} does not need lint"
        );
        assert!(
            text(&job["if"]).contains(PROVEN),
            "{id} runs on a proven push: its if is {:?}",
            job["if"]
        );
    }
}

#[test]
fn a_full_pull_request_run_records_the_tree_it_tested() {
    let ci = ci();
    let lint = &ci["jobs"]["lint"];
    let (_, name) = step_with_id(lint, "tested_tree").expect("lint has a step `tested_tree`");
    assert!(
        text(&name["run"]).contains(".github/scripts/proven-tree.sh artifact-name"),
        "{name:?}"
    );
    let upload = steps(lint)
        .into_iter()
        .find(|s| text(&s["uses"]).starts_with("actions/upload-artifact@"))
        .expect("lint uploads the record");
    assert_eq!(
        text(&upload["with"]["name"]),
        "${{ steps.tested_tree.outputs.name }}"
    );
    for step in [&name, &upload] {
        let cond = text(&step["if"]);
        assert!(
            cond.contains("github.event_name == 'pull_request'"),
            "{cond}"
        );
        assert!(
            cond.contains("!github.event.pull_request.draft"),
            "only a full run records: {cond}"
        );
    }
}

// ---- C: the hosted macOS lane once per change -----------------------------------------------------

#[test]
fn the_macos_lane_runs_on_the_full_run_and_never_on_a_proven_push() {
    let ci = ci();
    let cond = text(&ci["jobs"]["macos-tests"]["if"]);
    assert!(cond.contains("needs.lint.outputs.full == 'true'"), "{cond}");
    assert!(cond.contains(PROVEN), "{cond}");
}

// ---- E: a docs-only change skips the long jobs ---------------------------------------------------

#[test]
fn lint_decides_docs_only_once_for_the_long_jobs() {
    let ci = ci();
    let lint = &ci["jobs"]["lint"];
    let (_, scope) = step_with_id(lint, "scope").expect("lint has a step `scope`");
    assert!(
        text(&scope["run"]).contains(".github/scripts/docs-only.sh decide"),
        "{scope:?}"
    );
    assert_eq!(
        text(&lint["outputs"]["docs_only"]),
        "${{ steps.scope.outputs.docs_only }}"
    );
}

#[test]
fn a_docs_only_change_skips_the_long_jobs_at_job_level() {
    let ci = ci();
    for id in LONG_JOBS {
        let job = &ci["jobs"][*id];
        assert!(!job.is_null(), "ci.yml has no job {id}");
        assert!(
            text(&job["if"]).contains(DOCS_ONLY),
            "{id} does not skip a docs-only change at job level: {:?}",
            job["if"]
        );
        assert!(
            step_with_id(job, "scope").is_none(),
            "{id} still decides docs-only itself; lint decides it for the job"
        );
    }
    assert!(
        step_with_id(&ci["jobs"]["quality-gates"], "scope").is_some(),
        "quality-gates keeps its own docs-only step, so the required check says what it skipped"
    );
}

// ---- D: the small pull-request checks are one job ------------------------------------------------

#[test]
fn the_small_pull_request_checks_are_one_job() {
    let wf = workflow("pr-checks.yml");
    let ids = job_ids(&wf);
    assert_eq!(ids, vec!["pr-checks".to_string()], "one job: {ids:?}");
    let job = &wf["jobs"]["pr-checks"];
    let runs: String = steps(job).iter().map(|s| text(&s["run"]) + "\n").collect();
    for command in [
        "cargo xtask commit-roles",
        "cargo xtask changes check",
        "cargo xtask facade semver-check",
    ] {
        assert!(runs.contains(command), "pr-checks runs no `{command}`");
    }
}

/// NXS-436: v1's feed at the repository root and the xtask changelog that read it are gone, and
/// no PR check reads it. v1's history stays readable in `release-notes/v1.json` (NXS-435).
#[test]
fn v1s_root_feed_and_its_xtask_changelog_are_retired() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    for gone in ["release-notes.json", "xtask/src/changelog.rs"] {
        assert!(!root.join(gone).exists(), "{gone} is retired");
    }
    assert!(
        root.join("release-notes/v1.json").exists(),
        "v1's history stays readable in release-notes/v1.json"
    );
    let wf = workflow("pr-checks.yml");
    let runs: String = steps(&wf["jobs"]["pr-checks"])
        .iter()
        .map(|s| text(&s["run"]) + "\n")
        .collect();
    assert!(
        !runs.contains("cargo xtask changelog"),
        "pr-checks still runs v1's changelog"
    );
}

#[test]
fn the_folded_and_retired_workflows_are_gone() {
    for file in [
        "facade-semver.yml",
        "version-check.yml",
        "commit-roles.yml",
        "changes.yml",
        "changelog-check.yml",
    ] {
        assert!(
            !workflows().join(file).exists(),
            "{file} is folded into pr-checks.yml or retired"
        );
    }
    // v1's version check is retired on pull requests; it stays only on a `v*` tag, which
    // release.yml still builds betas and stables from.
    let wf = workflow("pr-checks.yml");
    let version = steps(&wf["jobs"]["pr-checks"])
        .into_iter()
        .find(|s| text(&s["run"]).contains("cargo xtask version check"))
        .expect("pr-checks checks a release tag against the workspace version");
    assert!(
        text(&version["if"]).contains("github.ref_type == 'tag'"),
        "{version:?}"
    );
    for entry in std::fs::read_dir(workflows()).unwrap() {
        let path = entry.unwrap().path();
        if path.ends_with("pr-checks.yml") {
            continue;
        }
        let body = std::fs::read_to_string(&path).unwrap();
        assert!(
            !body.contains("cargo xtask version check"),
            "{path:?} still runs v1's version check"
        );
    }
}
