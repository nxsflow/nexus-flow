//! What NXS-413 asks of `release.yml`, read from the file GitHub runs: the build compiles v2's
//! `nxs` package for every target and proves the binary carries the release key and version; the
//! publish job's self-verify is v2's own `nxs self-update` (`.github/scripts/self-verify.sh`); a
//! `workflow_dispatch` with `dry_run` builds, signs and verifies, and publishes nothing; and the
//! GitHub release body is the curated `release-notes/X.Y.Z.md` (NXS-359).

use std::path::Path;

use serde_yaml::Value;

fn release() -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.github/workflows/release.yml");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path:?}: {e}"));
    serde_yaml::from_str(&text).unwrap()
}

fn text(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_string()
}

fn steps(job: &Value) -> Vec<Value> {
    job["steps"].as_sequence().cloned().unwrap_or_default()
}

/// The index and step of the first step of `job` whose `run` contains `needle`.
fn step_running(job: &Value, needle: &str) -> Option<(usize, Value)> {
    steps(job)
        .into_iter()
        .enumerate()
        .find(|(_, s)| text(&s["run"]).contains(needle))
}

fn step_using(job: &Value, action: &str) -> Option<(usize, Value)> {
    steps(job)
        .into_iter()
        .enumerate()
        .find(|(_, s)| text(&s["uses"]).starts_with(action))
}

const NOT_DRY: &str = "needs.meta.outputs.dry_run != 'true'";

#[test]
fn the_build_compiles_v2s_nxs_package_for_every_target() {
    let wf = release();
    let build = &wf["jobs"]["build"];
    let targets: Vec<String> = build["strategy"]["matrix"]["include"]
        .as_sequence()
        .unwrap()
        .iter()
        .map(|t| text(&t["platform"]))
        .collect();
    assert_eq!(
        targets,
        [
            "darwin-aarch64",
            "darwin-x86_64",
            "linux-x86_64",
            "linux-aarch64"
        ]
    );
    let (at, step) = step_running(build, "-p nxs").expect("the build compiles the package nxs");
    let run = text(&step["run"]);
    assert!(run.contains("--message-format=json"), "{run}");
    assert!(
        run.contains(".target.name == \"nxs\""),
        "the binary is found by its bin target's name: {run}"
    );
    let (set_at, _) = step_running(build, "cargo xtask set-version \"$VERSION\" --no-lock")
        .expect("the build writes the release version into its checkout");
    assert!(set_at < at, "the version is written before the build");
    for s in steps(build) {
        assert!(
            !text(&s["run"]).contains("--bin nxs"),
            "no build by bin name alone: {s:?}"
        );
    }
}

#[test]
fn the_build_proves_the_binary_carries_the_release_key_and_version() {
    let wf = release();
    let build = &wf["jobs"]["build"];
    let (key_at, _) = step_running(build, "NXF_MINISIGN_PUBKEY//[[:space:]]/")
        .expect("an empty NXF_MINISIGN_PUBKEY fails the build");
    let (build_at, _) = step_running(build, "-p nxs").unwrap();
    assert!(key_at < build_at, "the key is required before compiling");
    let (carries_at, _) = step_running(build, "grep -aqF \"$key\" \"$BIN\"")
        .expect("the built binary carries the release key");
    assert!(carries_at > build_at);
    let (_, version) = step_running(build, "[ \"$out\" = \"nxs $VERSION\" ]")
        .expect("the binary reports the release version");
    assert!(text(&version["if"]).contains("linux-x86_64"));
    let (_, pack) = step_running(build, "tar -czf").unwrap();
    assert!(
        text(&pack["run"]).contains("cp \"$BIN\" \"$stage/nxs\""),
        "the archive holds the built binary as nxs"
    );
}

#[test]
fn the_self_verify_is_v2s_own_self_update() {
    let wf = release();
    let publish = &wf["jobs"]["publish"];
    let (at, _) = step_running(publish, "./.github/scripts/self-verify.sh")
        .expect("publish runs the self-verify script");
    let (sign_at, _) = step_running(publish, "minisign -S -H").unwrap();
    assert!(
        sign_at < at,
        "the self-verify checks the signatures just made"
    );
    for s in steps(publish) {
        assert!(
            !text(&s["run"]).contains("verify-signature"),
            "v1's verify-signature is gone: {s:?}"
        );
    }
    for gated in ["aws-actions/configure-aws-credentials"] {
        let (gated_at, _) = step_using(publish, gated).unwrap();
        assert!(at < gated_at, "the self-verify runs before {gated}");
    }
}

#[test]
fn a_dispatch_is_a_dry_run_unless_asked_otherwise() {
    let wf = release();
    let input = &wf["on"]["workflow_dispatch"]["inputs"]["dry_run"];
    assert_eq!(text(&input["type"]), "boolean", "{input:?}");
    assert_eq!(input["default"], Value::Bool(true), "{input:?}");
    let meta = &wf["jobs"]["meta"];
    assert_eq!(
        text(&meta["outputs"]["dry_run"]),
        "${{ steps.m.outputs.dry_run }}"
    );
    let (_, m) = step_running(meta, "dry_run=").unwrap();
    let run = text(&m["run"]);
    assert!(
        run.contains("if [ \"$EVENT_NAME\" = \"push\" ]"),
        "a tag push is never a dry run: {run}"
    );
}

#[test]
fn a_dry_run_publishes_nothing_and_says_so() {
    let wf = release();
    let jobs = &wf["jobs"];
    // The gate on a green CI run guards publishing; a dry run publishes nothing, so it skips it,
    // and build and publish run on a skipped gate only in a dry run.
    assert!(text(&jobs["ci-green"]["if"]).contains(NOT_DRY));
    for job in ["build", "publish"] {
        let cond = text(&jobs[job]["if"]);
        assert!(
            cond.contains("needs.ci-green.result == 'success'")
                && cond.contains("needs.ci-green.result == 'skipped'")
                && cond.contains("needs.meta.outputs.dry_run == 'true'"),
            "{job}: {cond}"
        );
    }
    for job in ["publish-npm", "refresh-staging-content"] {
        assert!(text(&jobs[job]["if"]).contains(NOT_DRY), "{job}");
    }
    let (_, notarize) = step_running(&jobs["build"], "xcrun notarytool submit").unwrap();
    assert!(text(&notarize["if"]).contains(NOT_DRY));

    let publish = &jobs["publish"];
    for s in steps(publish) {
        let run = text(&s["run"]);
        let uses = text(&s["uses"]);
        let publishes = uses.starts_with("aws-actions/")
            || run.contains("publish-release.sh")
            || run.contains("aws s3")
            || run.contains("gh release")
            || run.contains("NXS_${TARGET_ENV^^}_ACCOUNT_ID");
        if publishes {
            assert!(text(&s["if"]).contains(NOT_DRY), "{s:?}");
        }
        assert!(
            !uses.starts_with("actions/upload-artifact"),
            "no signed archive leaves the publish job: {s:?}"
        );
    }
    let said = steps(publish)
        .into_iter()
        .find(|s| text(&s["if"]).contains("needs.meta.outputs.dry_run == 'true'"))
        .expect("a dry run has a step of its own");
    let run = text(&said["run"]);
    assert!(run.contains("GITHUB_STEP_SUMMARY"), "{run}");
    assert!(run.contains("Nothing was published"), "{run}");
}

#[test]
fn the_release_body_is_the_curated_notes_file() {
    let wf = release();
    let publish = &wf["jobs"]["publish"];
    let (at, release) = step_running(publish, "gh release create").unwrap();
    let run = text(&release["run"]);
    assert!(
        run.contains("--notes-file \"$NOTES_FILE\""),
        "the body is the notes file: {run}"
    );
    assert!(!run.contains("changelog show"), "{run}");
    let (check_at, check) = step_running(publish, "release-notes/${VERSION%%-*}.md")
        .expect("the notes file is X.Y.Z.md for each beta and the stable of X.Y.Z");
    assert!(text(&check["if"]).contains(NOT_DRY));
    let (s3_at, _) = step_running(publish, "publish-release.sh").unwrap();
    assert!(
        check_at < s3_at && check_at < at,
        "a missing notes file stops the release before anything is published"
    );
}
