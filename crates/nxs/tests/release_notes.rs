//! `nxs release-notes [VERSION]` through the CLI (NXS-415). The forms of a version whose notes are
//! embedded are tested beside the command, against notes of the test's own; this build embeds
//! only what `release-notes/` holds.

use std::path::Path;

fn run(args: &[&str]) -> nxs::Outcome {
    let mut argv = vec!["nxs", "release-notes"];
    argv.extend_from_slice(args);
    nxs::run(argv, Path::new("."), || {
        panic!("release-notes opens no database")
    })
}

fn error_kind(out: &nxs::Outcome) -> String {
    assert_eq!(out.code, 1);
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    json["error"]["kind"].as_str().unwrap().to_owned()
}

#[test]
fn an_alpha_is_not_found() {
    assert_eq!(
        error_kind(&run(&["0.700.0-alpha.1", "--json"])),
        "not_found"
    );
}

#[test]
fn a_version_without_embedded_notes_is_not_found() {
    assert_eq!(error_kind(&run(&["0.0.1", "--json"])), "not_found");
}
