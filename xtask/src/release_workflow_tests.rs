//! What NXS-413 asks of `release.yml`, read from the file GitHub runs: the build compiles v2's
//! `nxs` package for every target and proves the binary carries the release key and version; the
//! publish job's self-verify is v2's own `nxs self-update` (`.github/scripts/self-verify.sh`); a
//! `workflow_dispatch` with `dry_run` builds, signs and verifies, and publishes nothing; and the
//! GitHub release body is the curated `release-notes/X.Y.Z.md` (NXS-359). The install smoke runs
//! v2's `nxs` on the two channels there are, beta and stable (NXS-355).

use std::path::Path;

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
    let (at, step) =
        step_running(build, "-p nxs --bin nxs").expect("the build compiles the package nxs");
    let run = text(&step["run"]);
    assert!(
        run.contains("bin=\"target/${TARGET}/release/nxs\""),
        "the binary is the one this build wrote: {run}"
    );
    let (set_at, _) = step_running(build, "cargo xtask set-version \"$VERSION\" --no-lock")
        .expect("the build writes the release version into its checkout");
    assert!(set_at < at, "the version is written before the build");
}

#[test]
fn the_build_proves_the_binary_carries_the_release_key_and_version() {
    let wf = release();
    let build = &wf["jobs"]["build"];
    let (key_at, _) = step_running(build, "${key//[[:space:]]/}")
        .expect("an empty key to compile in fails the build");
    let (build_at, _) = step_running(build, "-p nxs").unwrap();
    assert!(key_at < build_at, "the key is required before compiling");
    let (carries_at, _) = step_running(build, "grep -aqF \"$key\" \"$BIN\"")
        .expect("the built binary carries the release key");
    assert!(carries_at > build_at);
    // The log names the key the binary carries: the throwaway one in a dry run.
    let (_, carries) = step_running(build, "grep -aqF \"$key\" \"$BIN\"").unwrap();
    let run = text(&carries["run"]);
    assert!(run.contains("$NXF_MINISIGN_KEY_NAME"), "{run}");
    assert!(!run.contains("the release public key\""), "{run}");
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
    let (aws_at, _) = step_using(publish, "aws-actions/configure-aws-credentials").unwrap();
    assert!(
        at < aws_at,
        "the self-verify runs before any credential for publishing"
    );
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
    assert!(
        text(&jobs["refresh-staging-content"]["if"]).contains(NOT_DRY),
        "refresh-staging-content"
    );
    // The npm package left with the MCP server (NXS-368): no job stages it any more.
    assert!(
        jobs["publish-npm"].is_null(),
        "release.yml stages no npm package"
    );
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
        .find(|s| {
            text(&s["if"]).contains("needs.meta.outputs.dry_run == 'true'")
                && text(&s["run"]).contains("GITHUB_STEP_SUMMARY")
        })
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

#[test]
fn the_install_smoke_runs_v2s_nxs_on_beta_and_stable() {
    let wf: Value =
        serde_yaml::from_str(&read(".github/workflows/install-update-smoke.yml")).unwrap();
    let channel = &wf["on"]["workflow_dispatch"]["inputs"]["channel"];
    assert_eq!(text(&channel["type"]), "choice", "{channel:?}");
    let options: Vec<String> = channel["options"]
        .as_sequence()
        .unwrap()
        .iter()
        .map(text)
        .collect();
    assert_eq!(options, ["beta", "stable"]);
    assert!(!text(&channel["description"]).contains("alpha"));

    let smoke = read("tests/smoke-install-update.sh");
    assert!(
        !smoke.contains("alpha"),
        "the smoke offers no alpha channel"
    );
    assert!(
        !smoke.contains("$INSTALL_DIR/nxf"),
        "the smoke runs nxs, not v1's nxf link"
    );
    assert!(smoke.contains("\"$NXS_BIN\" --version"));
    assert!(
        smoke.contains("beta | stable) ;;"),
        "the smoke refuses any other channel"
    );
}

fn env_text(v: &Value) -> String {
    serde_yaml::to_string(&v["env"]).unwrap_or_default()
}

const RELEASE_SECRETS: &[&str] = &[
    "secrets.NXF_MINISIGN_PRIVATE_KEY",
    "secrets.NXF_MINISIGN_KEY_PASSWORD",
];

#[test]
fn a_dry_run_signs_with_a_throwaway_key_and_never_reads_the_release_key() {
    let wf = release();
    let jobs = &wf["jobs"];
    let meta = &jobs["meta"];
    let (_, make) = step_running(meta, "minisign -G -W").expect("meta makes a throwaway key pair");
    assert_eq!(text(&make["if"]), "steps.m.outputs.dry_run == 'true'");
    for out in ["dry_pubkey", "dry_secret_key"] {
        assert!(
            text(&meta["outputs"][out]).contains("steps."),
            "meta hands on {out}"
        );
    }
    // The release secret key is read only by a step that never runs in a dry run.
    for (id, job) in jobs.as_mapping().unwrap() {
        for s in steps(job) {
            let env = env_text(&s);
            if RELEASE_SECRETS.iter().any(|k| env.contains(k)) {
                assert!(text(&s["if"]).contains(NOT_DRY), "{}: {s:?}", text(id));
            }
        }
    }
    let publish = &jobs["publish"];
    let dry_sign = steps(publish)
        .into_iter()
        .find(|s| {
            text(&s["run"]).contains("minisign -S -H")
                && env_text(s).contains("needs.meta.outputs.dry_secret_key")
        })
        .expect("a dry run signs with the throwaway secret key");
    assert_eq!(
        text(&dry_sign["if"]),
        "needs.meta.outputs.dry_run == 'true'"
    );
    // The key compiled into nxs and the key the signatures are verified with are the throwaway
    // one in a dry run and the release key otherwise, chosen in a step, never by a fallback.
    for job in ["build", "publish"] {
        assert!(
            !env_text(&jobs[job]).contains("NXF_MINISIGN_PUBKEY"),
            "{job} sets no key for every step at once"
        );
        let (_, choose) = step_running(&jobs[job], "NXF_MINISIGN_PUBKEY=")
            .unwrap_or_else(|| panic!("{job} chooses the public key"));
        let env = env_text(&choose);
        assert!(
            env.contains("needs.meta.outputs.dry_pubkey")
                && env.contains("vars.NXF_MINISIGN_PUBKEY"),
            "{job}: {env}"
        );
        assert!(text(&choose["run"]).contains("GITHUB_ENV"));
    }
    let (choose_at, _) = step_running(&jobs["build"], "NXF_MINISIGN_PUBKEY=").unwrap();
    let (build_at, _) = step_running(&jobs["build"], "-p nxs --bin nxs").unwrap();
    assert!(choose_at < build_at);
}

#[test]
fn every_run_checks_the_release_public_key_is_well_formed() {
    let wf = release();
    let meta = &wf["jobs"]["meta"];
    let (_, check) =
        step_running(meta, "base64 -d").expect("meta checks NXF_MINISIGN_PUBKEY's shape");
    assert!(env_text(&check).contains("vars.NXF_MINISIGN_PUBKEY"));
    assert!(text(&check["if"]).is_empty(), "it runs in a dry run too");
    assert!(
        text(&check["run"]).contains("42"),
        "a minisign public key is 42 bytes"
    );
    for s in steps(meta) {
        assert!(
            !env_text(&s).contains("secrets."),
            "meta reads no secret: {s:?}"
        );
    }
}

#[test]
fn every_run_block_is_valid_bash() {
    let wf = release();
    let dir = std::env::temp_dir().join(format!("release-yml-bash-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut broken = Vec::new();
    for (id, job) in wf["jobs"].as_mapping().unwrap() {
        for (i, s) in steps(job).into_iter().enumerate() {
            let run = text(&s["run"]);
            if run.is_empty() {
                continue;
            }
            let file = dir.join(format!("{}-{i}.sh", text(id)));
            std::fs::write(&file, &run).unwrap();
            let out = std::process::Command::new("bash")
                .arg("-n")
                .arg(&file)
                .output()
                .unwrap();
            if !out.status.success() {
                broken.push(format!(
                    "{} step {i} ({}): {}",
                    text(id),
                    text(&s["name"]),
                    String::from_utf8_lossy(&out.stderr)
                ));
            }
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    assert!(broken.is_empty(), "{broken:#?}");
}
