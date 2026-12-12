//! What NXS-360 asks of `release.yml`, read from the file GitHub runs: a beta or stable tag is held
//! to `cargo xtask verify-tag` before anything is built; a beta tag publishes on the S3 channel
//! `beta` as a GitHub prerelease, a stable tag on `stable` as the latest release; after either,
//! `commit-back` carries the release index and notes (and a stable's shipped fragments) back to
//! `main` in a pull request; and the content refresh follows the merge of that pull request
//! (NXS-437). `promote.yml`'s flip of a prerelease is gone.

use std::path::Path;
use std::process::Command;

use serde_yaml::Value;

fn read(file: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(file);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path:?}: {e}"))
}

fn release() -> Value {
    serde_yaml::from_str(&read(".github/workflows/release.yml")).unwrap()
}

fn text(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_string()
}

fn steps(job: &Value) -> Vec<Value> {
    job["steps"].as_sequence().cloned().unwrap_or_default()
}

fn step_running(job: &Value, needle: &str) -> Option<(usize, Value)> {
    steps(job)
        .into_iter()
        .enumerate()
        .find(|(_, s)| text(&s["run"]).contains(needle))
}

fn needs(job: &Value) -> Vec<String> {
    match &job["needs"] {
        Value::Sequence(s) => s.iter().map(text).collect(),
        Value::String(s) => vec![s.clone()],
        _ => vec![],
    }
}

const NOT_DRY: &str = "needs.meta.outputs.dry_run != 'true'";
const PROD: &str = "needs.meta.outputs.is_prod == 'true'";

#[test]
fn a_tag_is_held_to_verify_tag_before_anything_is_built() {
    let wf = release();
    let meta = &wf["jobs"]["meta"];
    let checkout = &steps(meta)[0];
    assert!(text(&checkout["uses"]).starts_with("actions/checkout"));
    assert_eq!(
        checkout["with"]["fetch-depth"],
        Value::Number(0.into()),
        "verify-tag reads the history, the release branches and the tags"
    );
    let (_, verify) = step_running(
        meta,
        "cargo xtask verify-tag --tag \"$TAG\" --commit \"$SHA\"",
    )
    .expect("meta runs verify-tag on the tagged commit");
    // A tag push or tag-beta.yml's call (NXS-443): meta resolves the tag and its commit.
    assert_eq!(text(&verify["if"]), "steps.m.outputs.is_tag == 'true'");
    let env = serde_yaml::to_string(&verify["env"]).unwrap();
    assert!(
        env.contains("steps.m.outputs.tag") && env.contains("steps.m.outputs.sha"),
        "{env}"
    );
    assert!(
        text(&verify["run"]).contains("refs/remotes/origin/release/*"),
        "the release branches are fetched before the check"
    );
    for job in ["ci-green", "build", "publish"] {
        let mut reach = needs(&wf["jobs"][job]);
        if job == "publish" {
            reach.extend(needs(&wf["jobs"]["build"]));
        }
        assert!(reach.contains(&"meta".to_owned()), "{job} waits for meta");
    }
}

#[test]
fn a_beta_tag_keeps_its_stage_in_the_version() {
    let wf = release();
    let (_, m) = step_running(&wf["jobs"]["meta"], "dry_run=").unwrap();
    let run = text(&m["run"]);
    assert!(
        run.contains("(-beta\\.[1-9][0-9]*)?$"),
        "a tag push takes vX.Y.Z-beta.N as well as vX.Y.Z: {run}"
    );
    assert!(
        !run.contains("suffixes are a channel concept"),
        "the stage is part of a beta's version: {run}"
    );
}

#[test]
fn the_channel_is_the_ring_of_the_tag() {
    let wf = release();
    let meta = &wf["jobs"]["meta"];
    let channel = text(&meta["outputs"]["channel"]);
    assert!(
        channel.starts_with("${{ steps."),
        "the channel is decided, not fixed: {channel}"
    );
    let (verify_at, _) = step_running(meta, "cargo xtask verify-tag").unwrap();
    let (ring_at, ring) =
        step_running(meta, "channel=stable").expect("a stable tag publishes on the stable channel");
    assert!(
        verify_at < ring_at,
        "the channel comes from verify-tag's answer"
    );
    let run = text(&ring["run"]);
    assert!(run.contains("release) channel=stable"), "{run}");
    assert!(run.contains("beta) channel=beta"), "{run}");
    let publish = &wf["jobs"]["publish"];
    assert_eq!(
        text(&publish["env"]["CHANNEL"]),
        "${{ needs.meta.outputs.channel }}"
    );
    let (_, s3) = step_running(publish, "publish-release.sh").unwrap();
    assert!(
        !serde_yaml::to_string(&s3["env"])
            .unwrap()
            .contains("Beta-ring build."),
        "the manifest notes follow the channel"
    );
}

#[test]
fn a_beta_is_a_prerelease_and_a_stable_the_latest_release() {
    let wf = release();
    let publish = &wf["jobs"]["publish"];
    let (_, gh) = step_running(publish, "gh release create").unwrap();
    assert!(text(&gh["if"]).contains(PROD) && text(&gh["if"]).contains(NOT_DRY));
    let run = text(&gh["run"]);
    assert!(run.contains("--prerelease"), "{run}");
    assert!(run.contains("--latest"), "{run}");
    assert!(
        run.contains("\"$CHANNEL\" = \"stable\""),
        "the kind of release follows the channel: {run}"
    );
}

#[test]
fn commit_back_carries_the_index_to_main_in_a_pull_request() {
    let wf = release();
    let job = &wf["jobs"]["commit-back"];
    assert!(
        needs(job).contains(&"publish".to_owned()),
        "only what was published goes back"
    );
    let cond = text(&job["if"]);
    assert!(cond.contains(PROD) && cond.contains(NOT_DRY), "{cond}");
    assert_eq!(text(&job["permissions"]["contents"]), "write");
    assert_eq!(text(&job["permissions"]["pull-requests"]), "write");
    let checkout = steps(job)
        .into_iter()
        .find(|s| text(&s["uses"]).starts_with("actions/checkout"))
        .unwrap();
    assert_eq!(text(&checkout["with"]["ref"]), "main");
    assert_eq!(checkout["with"]["fetch-depth"], Value::Number(0.into()));
    let (back_at, back) =
        step_running(job, "cargo xtask commit-back --tag \"$TAG\"").expect("it runs commit-back");
    let (pr_at, pr) = step_running(job, "gh pr create").expect("it opens a pull request");
    assert!(back_at < pr_at);
    let run = text(&pr["run"]);
    assert!(run.contains("--base main"), "{run}");
    assert!(run.contains("--label skip-changes"), "{run}");
    assert!(
        !run.contains("skip-changelog"),
        "v1's label waives nothing any more: {run}"
    );
    assert!(
        run.contains("Role: release workflow"),
        "the commit names its role for the commit-roles check: {run}"
    );
    assert!(
        !run.contains("git push origin HEAD:main") && !run.contains("HEAD:refs/heads/main"),
        "main takes every change through a pull request: {run}"
    );
    let _ = back;
}

/// The website changelog is assembled from `release-notes/` on `main` (NXS-435), and a release
/// reaches `main` only when its commit-back PR is merged (NXS-437). So the release run publishes
/// no content, which would lack the new release, and the merge's push publishes both rings.
#[test]
fn the_content_refresh_follows_the_commit_back_merge() {
    let raw = read(".github/workflows/release.yml");
    assert!(
        !raw.contains("gh workflow run publish-content"),
        "release.yml publishes content before its commit-back reaches main"
    );
    let wf: Value = serde_yaml::from_str(&read(".github/workflows/publish-content.yml")).unwrap();
    let push = &wf["on"]["push"];
    let branches: Vec<String> = push["branches"]
        .as_sequence()
        .unwrap()
        .iter()
        .map(text)
        .collect();
    assert_eq!(branches, ["main"]);
    let paths: Vec<String> = push["paths"]
        .as_sequence()
        .unwrap()
        .iter()
        .map(text)
        .collect();
    assert!(paths.iter().any(|p| p == "release-notes/**"), "{paths:?}");
    let job = &wf["jobs"]["publish"];
    let envs = text(&job["strategy"]["matrix"]["env"]);
    assert!(
        envs.contains("github.event_name == 'push'") && envs.contains(r#"'["staging","prod"]'"#),
        "a push to main publishes staging and prod: {envs}"
    );
    assert!(
        envs.contains("inputs.env"),
        "a dispatch publishes the env it names: {envs}"
    );
    assert_eq!(
        job["strategy"]["fail-fast"],
        Value::Bool(false),
        "one env's failure does not cancel the other's publish"
    );
    let (_, resolve) = steps(job)
        .into_iter()
        .enumerate()
        .find(|(_, s)| text(&s["name"]) == "Resolve env")
        .unwrap();
    assert_eq!(text(&resolve["env"]["ENV"]), "${{ matrix.env }}");
    let run = text(&resolve["run"]);
    assert!(
        run.contains("prod)    channel=stable") && run.contains("staging) channel=beta"),
        "prod shows the stable ring, staging previews the beta ring: {run}"
    );
}

#[test]
fn no_workflow_flips_a_prerelease_to_stable() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.github/workflows");
    assert!(
        !dir.join("promote.yml").exists(),
        "a stable is published from its own tag (NXS-360)"
    );
    for entry in std::fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        let wf: Value = serde_yaml::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert!(
            wf["on"]["release"].is_null(),
            "{path:?} starts on a release event"
        );
    }
}

#[test]
fn publish_release_takes_only_the_beta_and_stable_channels() {
    let script =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../.github/scripts/publish-release.sh");
    for channel in ["alpha", "nightly"] {
        let out = Command::new("bash")
            .arg(&script)
            .env("VERSION", "0.700.0")
            .env("CHANNEL", channel)
            .env("ARTIFACT_BUCKET", "bucket")
            .env("DOMAIN", "https://example.invalid")
            .env("PATH", "/usr/bin:/bin")
            .output()
            .unwrap();
        let stderr = String::from_utf8_lossy(&out.stderr);
        let stdout = String::from_utf8_lossy(&out.stdout);
        assert!(!out.status.success(), "{channel}: {stdout}");
        assert!(
            format!("{stdout}{stderr}")
                .contains(&format!("channel '{channel}' is neither beta nor stable")),
            "{channel}: {stdout}{stderr}"
        );
    }
}
