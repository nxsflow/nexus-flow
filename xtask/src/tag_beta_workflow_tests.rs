//! What NXS-443 asks of `tag-beta.yml`, read from the file GitHub runs: pm starts it by
//! `workflow_dispatch` from `main` with a beta version and a commit; it refuses unless the inputs
//! are a beta and a full commit, the tag does not exist, `cargo xtask verify-tag` passes for the
//! tag on the commit (which holds the commit to `release/X.Y`) and a green `ci.yml` run exists for
//! the commit; only then does it create the annotated tag, with a token of the dedicated GitHub App
//! that the ruleset lets create beta tags (NXS-444). The job runs in the environment `release-tag`,
//! which holds the App's key and admits `main` only. A tag the App creates is a tag push, which
//! starts `release.yml` by itself, so nothing calls it.
//!
//! The steps that decide are run with bash here, not only read, so a refusal is seen refusing.

use std::path::Path;
use std::process::Command;

use serde_yaml::Value;

use crate::workflow_test_helpers::{
    env_text, run_blocks_bash_refuses, run_step, step_named, step_running, step_using, steps, text,
    workflow,
};

const COMMIT: &str = "0123456789abcdef0123456789abcdef01234567";

fn tag_beta() -> Value {
    workflow("tag-beta.yml")
}

fn tag_job(wf: &Value) -> Value {
    wf["jobs"]["tag"].clone()
}

fn inputs_step() -> Value {
    step_named(
        &tag_job(&tag_beta()),
        "The dispatch asks for a beta from main",
    )
    .expect("the tag job checks its inputs first")
    .1
}

fn check_inputs(r#ref: &str, version: &str, commit: &str) -> crate::workflow_test_helpers::StepRun {
    let dir = tempfile::tempdir().unwrap();
    run_step(
        &inputs_step(),
        &[("REF", r#ref), ("VERSION", version), ("COMMIT", commit)],
        dir.path(),
        None,
    )
}

#[test]
fn pm_dispatches_it_with_a_version_and_a_commit_and_nothing_else_starts_it() {
    let wf = tag_beta();
    let on = wf["on"].as_mapping().expect("on: is a mapping");
    let triggers: Vec<String> = on.keys().map(text).collect();
    assert_eq!(triggers, ["workflow_dispatch"]);
    let inputs = &wf["on"]["workflow_dispatch"]["inputs"];
    for name in ["version", "commit"] {
        assert_eq!(
            inputs[name]["required"],
            Value::Bool(true),
            "the input {name} is required"
        );
    }
    let env = env_text(&inputs_step());
    assert!(env.contains("github.event.inputs.version"), "{env}");
    assert!(env.contains("github.event.inputs.commit"), "{env}");
    assert!(env.contains("github.ref"), "{env}");
}

#[test]
fn a_beta_version_and_a_full_commit_from_main_name_the_tag() {
    let run = check_inputs("refs/heads/main", "0.700.0-beta.2", COMMIT);
    assert!(run.ok, "{}", run.log);
    assert_eq!(run.outputs["tag"], "v0.700.0-beta.2");
    assert_eq!(run.outputs["commit"], COMMIT);
}

#[test]
fn a_dispatch_from_any_branch_but_main_is_refused() {
    for r#ref in [
        "refs/heads/release/0.700",
        "refs/heads/carstenkoch/nxs-1-x",
        "refs/tags/v0.700.0-beta.1",
    ] {
        let run = check_inputs(r#ref, "0.700.0-beta.2", COMMIT);
        assert!(!run.ok, "{ref} was accepted");
        assert!(run.log.contains("main"), "{ref}: {}", run.log);
    }
}

#[test]
fn a_version_that_is_no_beta_is_refused() {
    for version in [
        "0.700.0",
        "v0.700.0-beta.2",
        "0.700.0-beta.0",
        "0.700.0-alpha.3",
        "0.700-beta.1",
        "0.700.0-beta.2 ",
        "0.700.0-beta.2; echo hi",
        "",
    ] {
        let run = check_inputs("refs/heads/main", version, COMMIT);
        assert!(!run.ok, "{version:?} was accepted");
        assert!(run.log.contains("X.Y.Z-beta.N"), "{version:?}: {}", run.log);
    }
}

#[test]
fn a_commit_that_is_no_full_sha_is_refused() {
    for commit in [
        "0123456",
        "release/0.700",
        "HEAD",
        "0123456789ABCDEF0123456789ABCDEF01234567",
        "0123456789abcdef0123456789abcdef012345678",
        "",
    ] {
        let run = check_inputs("refs/heads/main", "0.700.0-beta.2", commit);
        assert!(!run.ok, "{commit:?} was accepted");
        assert!(run.log.contains("40"), "{commit:?}: {}", run.log);
    }
}

/// A repository with one commit and the given tags, and a clone of it whose `origin` it is.
fn origin_and_clone(tags: &[&str]) -> (tempfile::TempDir, tempfile::TempDir) {
    let origin = tempfile::tempdir().unwrap();
    let git = |dir: &Path, args: &[&str]| {
        let out = Command::new("git")
            .args([
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@t",
                "-c",
                "init.defaultBranch=main",
            ])
            .args(args)
            .current_dir(dir)
            .output()
            .unwrap();
        assert!(out.status.success(), "git {args:?}: {out:?}");
    };
    git(origin.path(), &["init", "-q"]);
    git(
        origin.path(),
        &["commit", "-q", "--allow-empty", "-m", "one"],
    );
    for tag in tags {
        git(origin.path(), &["tag", "-a", tag, "-m", tag]);
    }
    let clone = tempfile::tempdir().unwrap();
    git(
        clone.path(),
        &["clone", "-q", origin.path().to_str().unwrap(), "."],
    );
    (origin, clone)
}

#[test]
fn a_tag_that_exists_is_refused() {
    let job = tag_job(&tag_beta());
    let (_, exists) =
        step_named(&job, "The tag does not exist yet").expect("the tag job checks the tag is new");
    let (_o, clone) = origin_and_clone(&["v0.700.0-beta.1"]);
    let run = run_step(&exists, &[("TAG", "v0.700.0-beta.1")], clone.path(), None);
    assert!(!run.ok, "an existing tag was accepted: {}", run.log);
    assert!(run.log.contains("v0.700.0-beta.1"), "{}", run.log);
    let run = run_step(&exists, &[("TAG", "v0.700.0-beta.2")], clone.path(), None);
    assert!(run.ok, "a new tag was refused: {}", run.log);
}

#[test]
fn verify_tag_holds_the_tag_to_its_release_branch_and_to_a_beta() {
    let job = tag_job(&tag_beta());
    let checkout = &steps(&job)[0];
    assert!(text(&checkout["uses"]).starts_with("actions/checkout"));
    assert_eq!(
        checkout["with"]["fetch-depth"],
        Value::Number(0.into()),
        "verify-tag reads the history, the release branches and the tags"
    );
    let (_, verify) = step_running(
        &job,
        "cargo xtask verify-tag --tag \"$TAG\" --commit \"$COMMIT\" --json",
    )
    .expect("the tag job runs verify-tag for the tag on the commit");
    let run = text(&verify["run"]);
    assert!(
        run.contains("refs/remotes/origin/release/*"),
        "the release branches are fetched before the check: {run}"
    );
    assert!(
        run.contains(".stage") && run.contains("beta"),
        "verify-tag's answer must be a beta: {run}"
    );
    let env = env_text(&verify);
    assert!(env.contains("steps.in.outputs.tag"), "{env}");
    assert!(env.contains("steps.in.outputs.commit"), "{env}");
}

#[test]
fn a_green_ci_run_for_the_commit_is_required() {
    let job = tag_job(&tag_beta());
    let (_, gate) = step_running(&job, "./.github/scripts/require-green-ci.sh")
        .expect("the tag job demands a green ci.yml run, as release.yml's ci-green does");
    let env = env_text(&gate);
    assert!(env.contains("SHA: ${{ steps.in.outputs.commit }}"), "{env}");
    assert!(env.contains("GH_TOKEN"), "{env}");
    assert_eq!(text(&job["permissions"]["actions"]), "read");
}

#[test]
fn the_annotated_tag_is_created_only_after_every_check() {
    let job = tag_job(&tag_beta());
    let (create_at, create) =
        step_running(&job, "git/tags").expect("the tag job creates an annotated tag object");
    for check in [
        "The dispatch asks for a beta from main",
        "The tag does not exist yet",
    ] {
        let (at, _) = step_named(&job, check).unwrap();
        assert!(at < create_at, "{check} runs before the tag is created");
    }
    for needle in ["cargo xtask verify-tag", "require-green-ci.sh"] {
        let (at, _) = step_running(&job, needle).unwrap();
        assert!(at < create_at, "{needle} runs before the tag is created");
    }
    assert!(
        text(&create["if"]).is_empty(),
        "the creation runs only when every step before it passed"
    );
    assert_eq!(
        text(&create["env"]["GH_TOKEN"]),
        "${{ steps.app.outputs.token }}",
        "the tag is created with the App's token, not GITHUB_TOKEN"
    );
}

#[test]
fn the_tag_job_runs_in_the_release_tag_environment_with_least_privilege() {
    let wf = tag_beta();
    let job = tag_job(&wf);
    assert_eq!(
        text(&job["environment"]),
        "release-tag",
        "the App's key lives in the environment that admits main only"
    );
    let perms: Vec<(String, String)> = job["permissions"]
        .as_mapping()
        .expect("the tag job names its permissions")
        .iter()
        .map(|(k, v)| (text(k), text(v)))
        .collect();
    assert_eq!(
        perms,
        [
            ("contents".to_string(), "read".to_string()),
            ("actions".to_string(), "read".to_string())
        ],
        "GITHUB_TOKEN reads only; the App's token writes the tag"
    );
}

#[test]
fn the_apps_token_is_minted_for_this_repository_after_every_check() {
    let job = tag_job(&tag_beta());
    let (mint_at, mint) = step_using(&job, "actions/create-github-app-token")
        .expect("the tag job mints the App's installation token");
    assert_eq!(text(&mint["id"]), "app");
    let with = &mint["with"];
    assert_eq!(text(&with["app-id"]), "${{ vars.RELEASE_TAG_APP_ID }}");
    assert_eq!(
        text(&with["private-key"]),
        "${{ secrets.RELEASE_TAG_APP_PRIVATE_KEY }}"
    );
    assert_eq!(text(&with["owner"]), "${{ github.repository_owner }}");
    assert_eq!(
        text(&with["repositories"]),
        "${{ github.event.repository.name }}",
        "the token reaches this repository only"
    );
    assert_eq!(
        text(&with["permission-contents"]),
        "write",
        "the token can write contents and nothing else"
    );
    for needle in ["cargo xtask verify-tag", "require-green-ci.sh"] {
        let (at, _) = step_running(&job, needle).unwrap();
        assert!(at < mint_at, "{needle} runs before the token exists");
    }
    let (create_at, _) = step_running(&job, "git/tags").unwrap();
    assert!(mint_at < create_at);
}

#[test]
fn the_key_and_the_token_never_reach_a_shell_but_through_env() {
    let wf = tag_beta();
    for (id, job) in wf["jobs"].as_mapping().unwrap() {
        for s in steps(job) {
            let run = text(&s["run"]);
            for secret in ["RELEASE_TAG_APP_PRIVATE_KEY", "steps.app.outputs.token"] {
                assert!(
                    !run.contains(secret),
                    "{} step {:?} names {secret} in its shell",
                    text(id),
                    text(&s["name"])
                );
            }
            let name = text(&s["uses"]);
            if serde_yaml::to_string(&s)
                .unwrap()
                .contains("RELEASE_TAG_APP_PRIVATE_KEY")
            {
                assert!(
                    name.starts_with("actions/create-github-app-token"),
                    "only the mint step reads the App's key, not {name:?}"
                );
            }
        }
    }
}

#[test]
fn the_tag_is_an_annotated_tag_object_on_the_commit_and_then_its_ref() {
    let job = tag_job(&tag_beta());
    let (_, create) = step_running(&job, "git/tags").unwrap();
    let bin = tempfile::tempdir().unwrap();
    let log = bin.path().join("gh.log");
    std::fs::write(
        bin.path().join("gh"),
        format!(
            "#!/usr/bin/env bash\nprintf '%s\\n' \"$*\" >> '{}'\ncase \"$*\" in *git/tags*) echo 1111111111111111111111111111111111111111 ;; *git/refs*) echo refs/tags/v0.700.0-beta.2 ;; esac\n",
            log.display()
        ),
    )
    .unwrap();
    Command::new("chmod")
        .args(["+x", bin.path().join("gh").to_str().unwrap()])
        .status()
        .unwrap();
    let cwd = tempfile::tempdir().unwrap();
    let run = run_step(
        &create,
        &[
            ("TAG", "v0.700.0-beta.2"),
            ("COMMIT", COMMIT),
            ("GH_REPO", "nxsflow/nexus-flow"),
            ("GH_TOKEN", "t"),
        ],
        cwd.path(),
        Some(bin.path()),
    );
    assert!(run.ok, "{}", run.log);
    let calls: Vec<String> = std::fs::read_to_string(&log)
        .unwrap()
        .lines()
        .map(str::to_string)
        .collect();
    assert_eq!(calls.len(), 2, "{calls:?}");
    let (object, reference) = (&calls[0], &calls[1]);
    assert!(
        object.contains("repos/nxsflow/nexus-flow/git/tags"),
        "{object}"
    );
    for field in [
        "tag=v0.700.0-beta.2",
        &format!("object={COMMIT}"),
        "type=commit",
        "message=",
    ] {
        assert!(object.contains(field), "{field} missing: {object}");
    }
    assert!(
        reference.contains("repos/nxsflow/nexus-flow/git/refs"),
        "{reference}"
    );
    assert!(
        reference.contains("ref=refs/tags/v0.700.0-beta.2"),
        "{reference}"
    );
    assert!(
        reference.contains("sha=1111111111111111111111111111111111111111"),
        "the ref points at the tag object, so the tag is annotated: {reference}"
    );
}

#[test]
fn the_tag_push_alone_starts_release_yml_once() {
    let wf = tag_beta();
    for (id, job) in wf["jobs"].as_mapping().unwrap() {
        assert!(
            text(&job["uses"]).is_empty(),
            "{} calls a workflow; the App's tag push starts release.yml",
            text(id)
        );
    }
    let release = workflow("release.yml");
    assert!(
        release["on"]["workflow_call"].is_null(),
        "release.yml takes no call, so one tag starts one run"
    );
    let tags: Vec<String> = release["on"]["push"]["tags"]
        .as_sequence()
        .unwrap()
        .iter()
        .map(text)
        .collect();
    assert_eq!(
        tags,
        ["v*", "!v*-alpha.*"],
        "a beta tag push starts release.yml"
    );
}

#[test]
fn one_beta_is_tagged_at_a_time() {
    let wf = tag_beta();
    let group = text(&wf["concurrency"]["group"]);
    assert!(group.starts_with("tag-beta"), "{group}");
    assert_eq!(wf["concurrency"]["cancel-in-progress"], Value::Bool(false));
    assert_eq!(text(&wf["permissions"]["contents"]), "read");
}

#[test]
fn every_run_block_is_valid_bash() {
    let broken = run_blocks_bash_refuses(&tag_beta());
    assert!(broken.is_empty(), "{broken:#?}");
}
