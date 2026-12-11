//! What NXS-420 asks of `alpha.yml`, read from the file GitHub runs: a dry run (a
//! `workflow_dispatch`) never reads the release secret key. `meta` makes a throwaway minisign key
//! pair for the run; the build compiles its public key into the dry run's `nxs`, and `publish`
//! signs with its secret key and verifies against it. Every run, the dry run included, checks
//! that `NXF_MINISIGN_PUBKEY` is set and well-formed, without reading the secret key. Only a real
//! alpha signs with the release key.

use std::path::Path;

use serde_yaml::Value;

fn alpha() -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.github/workflows/alpha.yml");
    let body = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path:?}: {e}"));
    serde_yaml::from_str(&body).unwrap()
}

fn text(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_string()
}

fn steps(job: &Value) -> Vec<Value> {
    job["steps"].as_sequence().cloned().unwrap_or_default()
}

fn env_text(v: &Value) -> String {
    serde_yaml::to_string(&v["env"]).unwrap_or_default()
}

/// The index and step of the first step of `job` whose `run` contains `needle`.
fn step_running(job: &Value, needle: &str) -> Option<(usize, Value)> {
    steps(job)
        .into_iter()
        .enumerate()
        .find(|(_, s)| text(&s["run"]).contains(needle))
}

const NOT_DRY: &str = "needs.meta.outputs.dry_run != 'true'";
const DRY: &str = "needs.meta.outputs.dry_run == 'true'";

const RELEASE_SECRETS: &[&str] = &[
    "secrets.NXF_MINISIGN_PRIVATE_KEY",
    "secrets.NXF_MINISIGN_KEY_PASSWORD",
];

#[test]
fn a_dry_run_makes_a_throwaway_key_pair_in_meta() {
    let wf = alpha();
    let meta = &wf["jobs"]["meta"];
    let (_, make) = step_running(meta, "minisign -G -W").expect("meta makes a throwaway key pair");
    assert_eq!(text(&make["if"]), "steps.commit.outputs.dry_run == 'true'");
    assert_eq!(
        text(&meta["outputs"]["dry_pubkey"]),
        format!("${{{{ steps.{}.outputs.pubkey }}}}", text(&make["id"]))
    );
    assert_eq!(
        text(&meta["outputs"]["dry_secret_key"]),
        format!("${{{{ steps.{}.outputs.secret_key }}}}", text(&make["id"]))
    );
    let (install_at, install) =
        step_running(meta, "apt-get install -y minisign").expect("meta installs minisign");
    let (make_at, _) = step_running(meta, "minisign -G -W").unwrap();
    assert!(install_at < make_at);
    assert_eq!(
        text(&install["if"]),
        "steps.commit.outputs.dry_run == 'true'"
    );
}

#[test]
fn a_dry_run_never_reads_the_release_secret_key() {
    let wf = alpha();
    let jobs = &wf["jobs"];
    let mut readers = 0;
    for (id, job) in jobs.as_mapping().unwrap() {
        assert!(
            !RELEASE_SECRETS.iter().any(|k| env_text(job).contains(k)),
            "{}: no job hands the release secret key to every step",
            text(id)
        );
        for s in steps(job) {
            if RELEASE_SECRETS.iter().any(|k| env_text(&s).contains(k)) {
                readers += 1;
                assert_eq!(text(id), "publish", "{s:?}");
                assert_eq!(text(&s["if"]), NOT_DRY, "{s:?}");
            }
        }
    }
    assert_eq!(readers, 1, "one step signs with the release key");
}

#[test]
fn a_dry_run_compiles_in_and_signs_with_the_throwaway_key() {
    let wf = alpha();
    let jobs = &wf["jobs"];
    // The key compiled into nxs and the key the signatures are verified with: the throwaway one in
    // a dry run and the release key otherwise, chosen in a step, never by a fallback.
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
                && env.contains("needs.meta.outputs.dry_run")
                && env.contains("vars.NXF_MINISIGN_PUBKEY"),
            "{job}: {env}"
        );
        let run = text(&choose["run"]);
        assert!(run.contains("GITHUB_ENV"), "{job}: {run}");
        assert!(
            run.contains("${key//[[:space:]]/}"),
            "{job}: an empty key fails: {run}"
        );
    }
    let build = &jobs["build"];
    let (choose_at, _) = step_running(build, "NXF_MINISIGN_PUBKEY=").unwrap();
    let (build_at, _) = step_running(build, "-p nxs").unwrap();
    assert!(choose_at < build_at, "the key is chosen before compiling");
    let (carries_at, carries) = step_running(build, "grep -aqF \"$key\" \"$BIN\"")
        .expect("the built binary carries the chosen key");
    assert!(build_at < carries_at);
    assert!(text(&carries["run"]).contains("$NXF_MINISIGN_KEY_NAME"));

    let publish = &jobs["publish"];
    let (dry_at, dry_sign) = steps(publish)
        .into_iter()
        .enumerate()
        .find(|(_, s)| {
            text(&s["run"]).contains("minisign -S -H")
                && env_text(s).contains("needs.meta.outputs.dry_secret_key")
        })
        .expect("a dry run signs with the throwaway secret key");
    assert_eq!(text(&dry_sign["if"]), DRY);
    let (choose_at, _) = step_running(publish, "NXF_MINISIGN_PUBKEY=").unwrap();
    let (verify_at, _) =
        step_running(publish, "minisign -V -P \"$key\"").expect("publish verifies every signature");
    assert!(dry_at < verify_at && choose_at < verify_at);
}

#[test]
fn only_a_real_alpha_signs_with_the_release_key() {
    let wf = alpha();
    let meta = &wf["jobs"]["meta"];
    let (_, commit) = step_running(meta, "dry_run=").unwrap();
    let run = text(&commit["run"]);
    assert!(
        run.contains("if [ \"$EVENT_NAME\" = \"workflow_run\" ]")
            && run.contains("sha=\"$RUN_SHA\"; dry_run=\"false\""),
        "only CI's workflow_run is a real alpha: {run}"
    );
    let publish = &wf["jobs"]["publish"];
    let (real_at, real) = steps(publish)
        .into_iter()
        .enumerate()
        .find(|(_, s)| env_text(s).contains("secrets.NXF_MINISIGN_PRIVATE_KEY"))
        .expect("a real alpha signs with the release key");
    assert!(text(&real["run"]).contains("minisign -S -H"));
    assert_eq!(text(&real["if"]), NOT_DRY);
    let (verify_at, _) = step_running(publish, "minisign -V -P \"$key\"").unwrap();
    assert!(real_at < verify_at);
    let (_, release) = step_running(publish, "gh release create").unwrap();
    assert_eq!(text(&release["if"]), NOT_DRY);
}

#[test]
fn every_run_checks_the_release_public_key_is_well_formed() {
    let wf = alpha();
    let meta = &wf["jobs"]["meta"];
    let (check_at, check) =
        step_running(meta, "base64 -d").expect("meta checks NXF_MINISIGN_PUBKEY's shape");
    assert!(env_text(&check).contains("vars.NXF_MINISIGN_PUBKEY"));
    assert!(text(&check["if"]).is_empty(), "it runs in a dry run too");
    let run = text(&check["run"]);
    assert!(
        run.contains("42"),
        "a minisign public key is 42 bytes: {run}"
    );
    assert!(
        run.contains("\"Ed\""),
        "it starts with the Ed algorithm: {run}"
    );
    let (commit_at, _) = step_running(meta, "dry_run=").unwrap();
    assert!(commit_at < check_at);
    for s in steps(meta) {
        assert!(
            !env_text(&s).contains("secrets."),
            "meta reads no secret: {s:?}"
        );
    }
}

#[test]
fn every_run_block_is_valid_bash() {
    let wf = alpha();
    let dir = std::env::temp_dir().join(format!("alpha-yml-bash-{}", std::process::id()));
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

/// NXS-429: an alpha is checked the way a beta or stable is. `publish` runs release.yml's
/// self-verify (`.github/scripts/self-verify.sh`, NXS-413): the archive's own `nxs` updates a copy
/// of itself from that archive through `nxs self-update`, after the archives are signed and before
/// anything leaves the job. The other archives are checked against their checksum and the same key.
#[test]
fn publish_self_verifies_the_archives_as_release_yml_does() {
    let wf = alpha();
    let publish = &wf["jobs"]["publish"];
    let (verify_at, verify) = step_running(publish, "./.github/scripts/self-verify.sh")
        .expect("publish runs the self-verify script");
    let env = env_text(&verify);
    assert!(
        env.contains("ARTIFACT_DIR: dist") && env.contains("PLATFORM: linux-x86_64"),
        "the script reads the downloaded linux-x86_64 archive: {env}"
    );
    assert!(text(&verify["if"]).is_empty(), "it runs in a dry run too");
    let run = text(&verify["run"]);
    assert!(
        run.contains("for p in darwin-aarch64 darwin-x86_64 linux-x86_64 linux-aarch64")
            && run.contains("sha256sum -c")
            && run.contains("minisign -V -P \"$key\""),
        "every archive against its checksum and the compiled-in key: {run}"
    );
    for (sign_at, _) in steps(publish)
        .into_iter()
        .enumerate()
        .filter(|(_, s)| text(&s["run"]).contains("minisign -S -H"))
    {
        assert!(
            sign_at < verify_at,
            "the self-verify checks the signatures just made"
        );
    }
    let (choose_at, _) = step_running(publish, "NXF_MINISIGN_PUBKEY=").unwrap();
    assert!(choose_at < verify_at);
    let (release_at, _) = step_running(publish, "gh release create").unwrap();
    assert!(
        verify_at < release_at,
        "nothing is published before the self-verify"
    );
    let (kept_at, _) = steps(publish)
        .into_iter()
        .enumerate()
        .find(|(_, s)| text(&s["uses"]).starts_with("actions/upload-artifact"))
        .expect("a dry run keeps its archives");
    assert!(verify_at < kept_at);

    // The script is in the repository: publish checks out the alpha's commit before it downloads
    // the archives, which a checkout into a non-empty workspace would wipe.
    let (checkout_at, checkout) = steps(publish)
        .into_iter()
        .enumerate()
        .find(|(_, s)| text(&s["uses"]).starts_with("actions/checkout"))
        .expect("publish checks out the repository for the script");
    assert_eq!(
        text(&checkout["with"]["ref"]),
        "${{ needs.meta.outputs.sha }}"
    );
    for (download_at, _) in steps(publish)
        .into_iter()
        .enumerate()
        .filter(|(_, s)| text(&s["uses"]).starts_with("actions/download-artifact"))
    {
        assert!(checkout_at < download_at);
    }
}

/// NXS-429: alphas are not notarized (owner, NXS-395), but if `ALPHA_DARWIN_SIGNING` is ever
/// switched on, a dry run still never reaches Apple. Every step that submits to Apple's notary
/// service or reads an Apple secret runs only in a real alpha, behind the switch; a dry run with the
/// switch on says in a notice that it skipped the darwin signing and notarization.
#[test]
fn a_dry_run_never_reaches_apple_even_with_darwin_signing_on() {
    let wf = alpha();
    let build = &wf["jobs"]["build"];
    let mut apple = 0;
    for s in steps(build) {
        let reaches_apple = text(&s["run"]).contains("notarytool")
            || text(&s["run"]).contains("codesign")
            || env_text(&s).contains("secrets.APPLE_");
        if reaches_apple {
            apple += 1;
            let cond = text(&s["if"]);
            assert!(
                cond.contains(NOT_DRY) && cond.contains("env.ALPHA_DARWIN_SIGNING == 'true'"),
                "{}: {cond}",
                text(&s["name"])
            );
        }
    }
    assert_eq!(apple, 1, "one step signs and notarizes the darwin binary");
    let notice = steps(build)
        .into_iter()
        .find(|s| {
            let cond = text(&s["if"]);
            cond.contains(DRY) && cond.contains("env.ALPHA_DARWIN_SIGNING == 'true'")
        })
        .expect("a dry run with the switch on says it skipped Apple");
    let run = text(&notice["run"]);
    assert!(
        run.contains("::notice::") && run.contains("not notarized"),
        "{run}"
    );
    assert!(!run.contains("notarytool") && !env_text(&notice).contains("secrets."));
    for s in steps(&wf["jobs"]["meta"])
        .into_iter()
        .chain(steps(&wf["jobs"]["publish"]))
    {
        assert!(
            !text(&s["run"]).contains("notarytool") && !env_text(&s).contains("secrets.APPLE_"),
            "only build reaches Apple: {s:?}"
        );
    }
}
