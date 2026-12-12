//! What NXS-443 asks of `release.yml` when `tag-beta.yml` calls it: `workflow_call` with the tag
//! gives the run the values a tag push gives it. In a called workflow `github.ref_name`,
//! `github.sha` and `github.event_name` are the caller's (`main`, its head, `workflow_dispatch`),
//! so `meta` resolves the tag and its commit once, from the push or from the input, and every
//! later job reads them from `meta` and checks out the tagged commit.

use std::path::Path;
use std::process::Command;

use serde_yaml::Value;

use crate::workflow_test_helpers::{run_step, step_named, step_using, steps, text, workflow};

fn release() -> Value {
    workflow("release.yml")
}

fn resolve_step() -> Value {
    step_running_id(&release()["jobs"]["meta"], "m")
}

fn step_running_id(job: &Value, id: &str) -> Value {
    steps(job)
        .into_iter()
        .find(|s| text(&s["id"]) == id)
        .unwrap_or_else(|| panic!("no step with id {id}"))
}

#[test]
fn release_yml_takes_a_tag_through_workflow_call() {
    let wf = release();
    let tag = &wf["on"]["workflow_call"]["inputs"]["tag"];
    assert_eq!(text(&tag["type"]), "string");
    assert_eq!(tag["required"], Value::Bool(true));
    let env = serde_yaml::to_string(&resolve_step()["env"]).unwrap();
    assert!(env.contains("INPUT_TAG: ${{ inputs.tag }}"), "{env}");
    let outputs = &wf["jobs"]["meta"]["outputs"];
    for out in ["tag", "sha", "is_tag"] {
        assert_eq!(
            text(&outputs[out]),
            format!("${{{{ steps.m.outputs.{out} }}}}"),
            "meta hands on {out}"
        );
    }
}

/// A repository with one commit, an annotated tag `v1.2.3-beta.1` on it, and a second commit on
/// top, as a checkout of the caller's `main` would hold it. Returns the tagged commit.
fn repo_with_tag(dir: &Path) -> String {
    let git = |args: &[&str]| {
        let out = Command::new("git")
            .args(["-c", "user.name=t", "-c", "user.email=t@t"])
            .args(args)
            .current_dir(dir)
            .output()
            .unwrap();
        assert!(out.status.success(), "git {args:?}: {out:?}");
        String::from_utf8(out.stdout).unwrap().trim().to_string()
    };
    git(&["init", "-q"]);
    git(&["commit", "-q", "--allow-empty", "-m", "tagged"]);
    git(&["tag", "-a", "v1.2.3-beta.1", "-m", "beta"]);
    let tagged = git(&["rev-parse", "HEAD"]);
    git(&["commit", "-q", "--allow-empty", "-m", "later"]);
    tagged
}

#[test]
fn a_call_resolves_the_tag_and_its_commit_as_a_tag_push_does() {
    let dir = tempfile::tempdir().unwrap();
    let tagged = repo_with_tag(dir.path());
    // What the called workflow sees: the caller's event, ref, head and dispatch inputs.
    let call = run_step(
        &resolve_step(),
        &[
            ("EVENT_NAME", "workflow_dispatch"),
            ("REF_NAME", "main"),
            ("EVENT_SHA", "ffffffffffffffffffffffffffffffffffffffff"),
            ("INPUT_TAG", "v1.2.3-beta.1"),
            ("INPUT_VERSION", "1.2.3-beta.1"),
            ("INPUT_DRY_RUN", ""),
        ],
        dir.path(),
        None,
    );
    assert!(call.ok, "{}", call.log);
    let push = run_step(
        &resolve_step(),
        &[
            ("EVENT_NAME", "push"),
            ("REF_NAME", "v1.2.3-beta.1"),
            ("EVENT_SHA", &tagged),
            ("INPUT_TAG", ""),
            ("INPUT_VERSION", ""),
            ("INPUT_DRY_RUN", ""),
        ],
        dir.path(),
        None,
    );
    assert!(push.ok, "{}", push.log);
    for (out, want) in [
        ("tag", "v1.2.3-beta.1"),
        ("sha", tagged.as_str()),
        ("is_tag", "true"),
        ("env", "prod"),
        ("is_prod", "true"),
        ("dry_run", "false"),
        ("version", "1.2.3-beta.1"),
    ] {
        assert_eq!(
            call.outputs.get(out).map(String::as_str),
            Some(want),
            "call: {out}"
        );
        assert_eq!(
            push.outputs.get(out).map(String::as_str),
            Some(want),
            "push: {out}"
        );
    }
}

#[test]
fn a_call_with_a_tag_that_is_no_beta_or_stable_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    repo_with_tag(dir.path());
    for tag in ["v1.2.3-alpha.1", "main", "1.2.3-beta.1"] {
        let run = run_step(
            &resolve_step(),
            &[
                ("EVENT_NAME", "workflow_dispatch"),
                ("REF_NAME", "main"),
                ("EVENT_SHA", "ffffffffffffffffffffffffffffffffffffffff"),
                ("INPUT_TAG", tag),
                ("INPUT_VERSION", ""),
                ("INPUT_DRY_RUN", ""),
            ],
            dir.path(),
            None,
        );
        assert!(!run.ok, "{tag} was accepted: {:?}", run.outputs);
        assert!(
            run.log.contains(&format!("tag '{tag}' is neither")),
            "{tag}: {}",
            run.log
        );
    }
}

#[test]
fn a_plain_dispatch_is_still_a_dry_run_and_no_tag() {
    let dir = tempfile::tempdir().unwrap();
    repo_with_tag(dir.path());
    let run = run_step(
        &resolve_step(),
        &[
            ("EVENT_NAME", "workflow_dispatch"),
            ("REF_NAME", "main"),
            ("EVENT_SHA", "ffffffffffffffffffffffffffffffffffffffff"),
            ("INPUT_TAG", ""),
            ("INPUT_VERSION", "1.2.3"),
            ("INPUT_DRY_RUN", "true"),
        ],
        dir.path(),
        None,
    );
    assert!(run.ok, "{}", run.log);
    assert_eq!(run.outputs["is_tag"], "false");
    assert_eq!(run.outputs["tag"], "");
    assert_eq!(
        run.outputs["sha"],
        "ffffffffffffffffffffffffffffffffffffffff"
    );
    assert_eq!(run.outputs["dry_run"], "true");
    assert_eq!(run.outputs["env"], "staging");
}

#[test]
fn every_job_checks_out_the_tagged_commit() {
    let wf = release();
    let (_, meta) = step_using(&wf["jobs"]["meta"], "actions/checkout").unwrap();
    assert_eq!(text(&meta["with"]["ref"]), "${{ inputs.tag }}");
    for job in ["ci-green", "build", "publish"] {
        let (_, checkout) = step_using(&wf["jobs"][job], "actions/checkout")
            .unwrap_or_else(|| panic!("{job} checks out"));
        assert_eq!(
            text(&checkout["with"]["ref"]),
            "${{ needs.meta.outputs.sha }}",
            "{job} checks out the tagged commit, not the caller's"
        );
    }
}

#[test]
fn only_meta_reads_the_push_events_tag_and_commit() {
    let wf = release();
    for (id, job) in wf["jobs"].as_mapping().unwrap() {
        let id = text(id);
        let mut job = job.clone();
        if id == "meta" {
            let kept: Vec<Value> = steps(&job)
                .into_iter()
                .filter(|s| text(&s["id"]) != "m")
                .collect();
            job["steps"] = Value::Sequence(kept);
        }
        let body = serde_yaml::to_string(&job).unwrap();
        for push_only in [
            "github.ref_name",
            "github.sha",
            "github.event_name == 'push'",
        ] {
            assert!(
                !body.contains(push_only),
                "{id} reads {push_only}, which a call from tag-beta.yml does not set to the tag"
            );
        }
    }
    let meta = &wf["jobs"]["meta"];
    let (_, verify) = step_named(meta, "The tag may be published (verify-tag)").unwrap();
    assert_eq!(text(&verify["if"]), "steps.m.outputs.is_tag == 'true'");
    assert_eq!(text(&verify["env"]["TAG"]), "${{ steps.m.outputs.tag }}");
    assert_eq!(text(&verify["env"]["SHA"]), "${{ steps.m.outputs.sha }}");
}

#[test]
fn a_call_and_a_push_of_one_tag_share_a_concurrency_group() {
    let group = text(&release()["concurrency"]["group"]);
    assert!(
        group.contains("format('refs/tags/{0}', inputs.tag)") && group.contains("github.ref"),
        "{group}"
    );
}
