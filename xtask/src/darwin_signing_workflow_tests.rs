//! What NXS-525 asks of the darwin signing in `release.yml` and `alpha.yml`: every darwin binary
//! is signed with an explicit, fixed code-signing identifier (`codesign -i`), never one codesign
//! takes from the file name, and the signing step checks the identifier the signature carries
//! before the binary goes on to notarization. The macOS keychain lets a signed update open the
//! device keys only while the identifier and the team stay the same (NXS-500).

use std::path::Path;

use serde_yaml::Value;

use crate::workflow_test_helpers::{read, step_named, text, workflow};

/// The identifier `nxs` is signed with. It must never change: see the NXS-525 decision.
const NXS_IDENTIFIER: &str = "com.nxsflow.nxs";

/// The script that reads a signature's identifier and fails when it is not the expected one.
const CHECK: &str = ".github/scripts/codesign-identifier.sh";

/// The darwin signing step of each workflow, by workflow file and step name.
const SIGNING_STEPS: &[(&str, &str)] = &[
    (
        "release.yml",
        "Sign + notarize darwin binaries (Developer ID)",
    ),
    (
        "alpha.yml",
        "Sign + notarize the darwin binary (Developer ID)",
    ),
];

fn signing_step(file: &str, name: &str) -> String {
    let wf: Value = workflow(file);
    let (_, step) = step_named(&wf["jobs"]["build"], name)
        .unwrap_or_else(|| panic!("{file}: build has the step {name:?}"));
    text(&step["run"])
}

/// The lines of a shell block that run `codesign` to sign (with `--sign`).
fn signing_lines(run: &str) -> Vec<&str> {
    run.lines()
        .map(str::trim)
        .filter(|l| !l.starts_with('#'))
        .filter(|l| l.split_whitespace().next() == Some("codesign") && l.contains("--sign"))
        .collect()
}

#[test]
fn every_darwin_signature_names_its_fixed_identifier() {
    for (file, name) in SIGNING_STEPS {
        let run = signing_step(file, name);
        let signs = signing_lines(&run);
        assert_eq!(
            signs.len(),
            1,
            "{file}: nxs is the one darwin binary signed: {signs:?}"
        );
        for line in signs {
            let words: Vec<&str> = line.split_whitespace().collect();
            let at = words
                .iter()
                .position(|w| *w == "-i" || *w == "--identifier")
                .unwrap_or_else(|| panic!("{file}: codesign names an identifier: {line}"));
            assert_eq!(
                words.get(at + 1).copied(),
                Some(NXS_IDENTIFIER),
                "{file}: nxs is signed as {NXS_IDENTIFIER}: {line}"
            );
        }
    }
}

#[test]
fn the_signing_step_checks_the_identifier_before_notarizing() {
    for (file, name) in SIGNING_STEPS {
        let run = signing_step(file, name);
        let sign = run
            .find(signing_lines(&run)[0])
            .expect("the step signs nxs");
        let check = run
            .find(&format!("{CHECK} "))
            .unwrap_or_else(|| panic!("{file}: the step runs {CHECK}"));
        let notarize = run.find("notarytool submit").expect("the step notarizes");
        assert!(
            sign < check && check < notarize,
            "{file}: the check runs after codesign and before notarytool"
        );
        let line = run[check..].lines().next().unwrap();
        assert!(
            line.trim_end().ends_with(&format!(" {NXS_IDENTIFIER}")),
            "{file}: the check expects {NXS_IDENTIFIER}: {line}"
        );
    }
}

/// Run the check script against a fake `codesign` that answers `--display --verbose=4` with
/// `display` on stderr, as codesign does, and exits with `code`.
fn run_check(display: &str, code: i32) -> (bool, String) {
    let dir = tempfile::tempdir().unwrap();
    let bin = dir.path().join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let answer = dir.path().join("display");
    std::fs::write(&answer, format!("{display}\n")).unwrap();
    let fake = bin.join("codesign");
    std::fs::write(
        &fake,
        format!(
            "#!/usr/bin/env bash\n[ \"$1 $2\" = \"--display --verbose=4\" ] || exit 9\n\
             cat '{}' >&2\nexit {code}\n",
            answer.display()
        ),
    )
    .unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(CHECK);
    assert!(!read(CHECK).is_empty());
    let out = std::process::Command::new("bash")
        .arg(&script)
        .arg(dir.path().join("nxs"))
        .arg(NXS_IDENTIFIER)
        .env(
            "PATH",
            format!("{}:{}", bin.display(), std::env::var("PATH").unwrap()),
        )
        .output()
        .unwrap();
    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    (out.status.success(), log)
}

#[test]
fn the_check_passes_for_the_fixed_identifier() {
    let (ok, log) = run_check(
        "Executable=/tmp/nxs\nIdentifier=com.nxsflow.nxs\nFormat=Mach-O thin (arm64)",
        0,
    );
    assert!(ok, "{log}");
}

#[test]
fn the_check_fails_for_an_identifier_from_the_file_name() {
    let (ok, log) = run_check(
        "Executable=/tmp/nxs\nIdentifier=nxs\nFormat=Mach-O thin (arm64)",
        0,
    );
    assert!(!ok, "{log}");
    assert!(log.contains("::error::"), "{log}");
}

#[test]
fn the_check_fails_for_an_identifier_that_only_starts_with_the_fixed_one() {
    let (ok, log) = run_check("Identifier=com.nxsflow.nxs.beta", 0);
    assert!(!ok, "{log}");
}

#[test]
fn the_check_fails_without_an_identifier_or_when_codesign_fails() {
    let (ok, log) = run_check("Executable=/tmp/nxs", 0);
    assert!(!ok, "{log}");
    let (ok, log) = run_check("nxs: code object is not signed at all", 1);
    assert!(!ok, "{log}");
    assert!(log.contains("::error::"), "{log}");
}
