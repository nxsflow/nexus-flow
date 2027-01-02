//! What NXS-410 asks of the CI workflows, read from the files GitHub runs: a push run skips every
//! job on a tree a green, full pull_request run already tested (A), the hosted macOS lane runs once
//! per change (C), the small pull-request checks are one job (D), and a docs-only change skips the
//! long jobs at job level (E). NXS-436 retires v1's root feed and the check that read it. NXS-705
//! runs the release-profile tests in shards beside the debug tests, and `quality-gates` collects
//! them (F).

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

fn step_named(job: &Value, name: &str) -> Option<(usize, Value)> {
    steps(job)
        .into_iter()
        .enumerate()
        .find(|(_, s)| text(&s["name"]) == name)
}

fn step_with_id(job: &Value, id: &str) -> Option<(usize, Value)> {
    steps(job)
        .into_iter()
        .enumerate()
        .find(|(_, s)| text(&s["id"]) == id)
}

const PROVEN: &str = "needs.lint.outputs.proven != 'true'";
const DOCS_ONLY: &str = "needs.lint.outputs.docs_only != 'true'";

/// The jobs a docs-only change skips at job level (E). `tests-debug` keeps its own docs-only step:
/// it says by name what it did not run, and `quality-gates`, the required check, reads its result.
const LONG_JOBS: &[&str] = &["macos-tests", "tests-release"];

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

/// The record a later push proves its tree by is written by `quality-gates`, after it found every
/// shard and the debug job green (NXS-705): a step with the default `if:` runs only when every
/// step before it succeeded.
#[test]
fn a_full_pull_request_run_records_the_tree_only_after_every_shard_passed() {
    let ci = ci();
    let lint = &ci["jobs"]["lint"];
    assert!(
        step_with_id(lint, "tested_tree").is_none()
            && !steps(lint)
                .iter()
                .any(|s| text(&s["uses"]).starts_with("actions/upload-artifact@")),
        "lint records the tree before the tests ran"
    );
    let gates = &ci["jobs"]["quality-gates"];
    let (at, name) = step_with_id(gates, "tested_tree").expect("quality-gates has `tested_tree`");
    assert!(
        text(&name["run"]).contains(".github/scripts/proven-tree.sh artifact-name"),
        "{name:?}"
    );
    let release = step_named(gates, "Tests (release)")
        .expect("a step Tests (release)")
        .0;
    let debug = step_named(gates, "Tests (debug)")
        .expect("a step Tests (debug)")
        .0;
    assert!(
        at > release && at > debug,
        "the record comes after the checks"
    );
    let (_, upload) = steps(gates)
        .into_iter()
        .enumerate()
        .find(|(_, s)| text(&s["uses"]).starts_with("actions/upload-artifact@"))
        .expect("quality-gates uploads the record");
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
        for status in ["always()", "cancelled()", "failure()", "success() ||"] {
            assert!(
                !cond.contains(status),
                "the record is written only when every step before passed: {cond}"
            );
        }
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
        step_with_id(&ci["jobs"]["tests-debug"], "scope").is_some(),
        "tests-debug keeps its own docs-only step, so it says what it skipped"
    );
    let lint = &ci["jobs"]["lint"];
    let (_, scope) = step_with_id(lint, "scope").unwrap();
    assert!(
        text(&scope["run"]).contains("Tests (release"),
        "lint's docs-only notice names the release shards it skips: {scope:?}"
    );
}

// ---- F: the release tests in shards, collected by `quality-gates` (NXS-705) ---------------------

const FULL: &str = "needs.lint.outputs.full == 'true'";

#[test]
fn the_release_shards_run_beside_the_debug_job_on_the_full_run() {
    let ci = ci();
    let shards = &ci["jobs"]["tests-release"];
    assert_eq!(
        needs(shards),
        vec!["lint"],
        "the shards wait for lint alone"
    );
    let cond = text(&shards["if"]);
    for part in [PROVEN, FULL, DOCS_ONLY] {
        assert!(cond.contains(part), "{cond} lacks {part}");
    }
    assert_eq!(shards["strategy"]["fail-fast"].as_bool(), Some(false));
    let debug = &ci["jobs"]["tests-debug"];
    assert_eq!(needs(debug), vec!["lint"]);
    let runs: Vec<String> = steps(debug).iter().map(|s| text(&s["run"])).collect();
    assert!(
        runs.iter()
            .any(|r| r.trim() == "cargo test --all --no-fail-fast"),
        "{runs:?}"
    );
    for check in [
        "runners",
        "macos-tests",
        "release-shards",
        "platforms",
        "channels",
    ] {
        assert!(
            runs.iter()
                .any(|r| r.trim() == format!("cargo xtask {check} check")),
            "tests-debug runs no `cargo xtask {check} check`"
        );
    }
}

#[test]
fn the_release_shards_share_one_cache_that_one_shard_saves() {
    let ci = ci();
    let cache = steps(&ci["jobs"]["tests-release"])
        .into_iter()
        .find(|s| text(&s["uses"]).starts_with("Swatinem/rust-cache@"))
        .expect("the shards restore a cache");
    assert_eq!(text(&cache["with"]["shared-key"]), "release-tests");
    assert_eq!(
        text(&cache["with"]["save-if"]),
        "${{ matrix.shard == 1 }}",
        "one shard saves, so six shards take one entry of the repository's cache"
    );
}

#[test]
fn every_long_job_has_its_own_timeout() {
    let ci = ci();
    for (id, want) in [
        ("tests-debug", 60),
        ("tests-release", 45),
        ("quality-gates", 10),
    ] {
        assert_eq!(
            ci["jobs"][id]["timeout-minutes"].as_u64(),
            Some(want),
            "{id}'s timeout"
        );
    }
}

/// `quality-gates` is the required check. GitHub counts a skipped check as passing, so it must not
/// skip when a job it needs went red: `!cancelled()` runs it then. It still skips where the gate
/// skipped before: a proven push, and a pull request in the middle of a stack, whose lint is
/// skipped. A run cancelled as a whole (a newer event on the same head) leaves it cancelled, not
/// red, which `always()` would not.
#[test]
fn quality_gates_runs_after_every_needed_job_unless_the_run_was_cancelled() {
    let ci = ci();
    let gates = &ci["jobs"]["quality-gates"];
    let mut got = needs(gates);
    got.sort();
    assert_eq!(got, vec!["lint", "tests-debug", "tests-release"]);
    let cond = text(&gates["if"]);
    assert!(cond.contains("!cancelled()"), "{cond}");
    assert!(!cond.contains("always()"), "{cond}");
    assert!(cond.contains("needs.lint.result != 'skipped'"), "{cond}");
    assert!(cond.contains(PROVEN), "{cond}");
}

/// Runs a step's script with bash, with `env` as its environment.
fn run_step(step: &Value, env: &[(&str, &str)]) -> bool {
    let script = text(&step["run"]);
    let mut command = std::process::Command::new("bash");
    command
        .args(["-euo", "pipefail", "-c", &script])
        .env_clear();
    command.env("PATH", std::env::var_os("PATH").unwrap_or_default());
    for (k, v) in env {
        command.env(k, v);
    }
    command.output().unwrap().status.success()
}

/// The step's `env`, with each `${{ needs.<job>.result }}` replaced by `result`.
fn step_env(step: &Value, job: &str, result: &str) -> Vec<(String, String)> {
    let expr = format!("${{{{ needs.{job}.result }}}}");
    step["env"]
        .as_mapping()
        .into_iter()
        .flatten()
        .map(|(k, v)| (text(k), text(v).replace(&expr, result)))
        .collect()
}

/// The two checks, run for every result a needed job can have: only `success` passes. A matrix
/// job's result is `failure` when a shard failed and `cancelled` when one timed out or was
/// cancelled alone; `skipped` where the job should have run is red too.
#[test]
fn quality_gates_is_green_only_when_the_debug_job_and_every_shard_are() {
    let ci = ci();
    let gates = &ci["jobs"]["quality-gates"];
    for (step, job) in [
        ("Tests (debug)", "tests-debug"),
        ("Tests (release)", "tests-release"),
    ] {
        let (_, step) = step_named(gates, step).unwrap_or_else(|| panic!("a step {step}"));
        assert!(
            step["env"].as_mapping().is_some_and(|m| m
                .values()
                .any(|v| text(v) == format!("${{{{ needs.{job}.result }}}}"))),
            "{step:?} reads needs.{job}.result through env"
        );
        for result in ["success", "failure", "cancelled", "skipped"] {
            let env = step_env(&step, job, result);
            let env: Vec<(&str, &str)> =
                env.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
            assert_eq!(
                run_step(&step, &env),
                result == "success",
                "{job} {result}: {step:?}"
            );
        }
    }
    let (_, release) = step_named(gates, "Tests (release)").unwrap();
    let cond = text(&release["if"]);
    assert!(cond.contains(FULL) && cond.contains(DOCS_ONLY), "{cond}");
    let (_, debug) = step_named(gates, "Tests (debug)").unwrap();
    assert!(text(&debug["if"]).is_empty(), "the debug check always runs");
    let (_, lint) = step_named(gates, "Lint").expect("a step Lint");
    for result in ["success", "failure", "cancelled"] {
        let env = step_env(&lint, "lint", result);
        let env: Vec<(&str, &str)> = env.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
        assert_eq!(run_step(&lint, &env), result == "success", "lint {result}");
    }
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
