use super::*;
use crate::Terminal;

const FILE: &str = "## New in this version\n\n- One.\n";

fn print(version: &str, format: Format) -> Outcome {
    let notes = Notes::from_files([("0.700.0", FILE)]);
    let args = ReleaseNotesArgs {
        version: Some(version.into()),
    };
    run_in(&notes, args, format)
}

fn stdout(outcome: &Outcome) -> String {
    assert_eq!(
        outcome.code,
        0,
        "{}",
        String::from_utf8_lossy(&outcome.stderr)
    );
    String::from_utf8(outcome.stdout.clone()).unwrap()
}

#[test]
fn json_gives_version_ring_and_markdown() {
    let out = stdout(&print("0.700.0-beta.2", Format::Json));
    assert_eq!(
        out,
        "{\"version\":\"0.700.0-beta.2\",\"ring\":\"beta\",\"markdown\":\"## New in this version\\n\\n- One.\\n\"}\n"
    );
}

#[test]
fn md_gives_the_file_as_is() {
    assert_eq!(stdout(&print("0.700.0", Format::Md)), FILE);
}

#[test]
fn the_screen_names_the_version_and_its_ring_above_the_notes() {
    let style = Style::new(Terminal::NONE, false);
    assert_eq!(
        stdout(&print("0.700.0", Format::Pretty(style))),
        format!("nexus-flow 0.700.0 (stable)\n\n{FILE}")
    );
}

#[test]
fn an_alpha_is_refused_with_not_found_saying_alphas_have_none() {
    let out = print("0.700.0-alpha.3", Format::Json);
    assert_eq!(out.code, 1);
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(json["error"]["kind"], "not_found");
    let msg = json["error"]["msg"].as_str().unwrap();
    assert!(
        msg.contains("0.700.0-alpha.3") && msg.contains("alpha"),
        "{msg}"
    );
}

#[test]
fn an_unknown_version_is_refused_with_not_found() {
    let out = print("0.702.0", Format::Json);
    assert_eq!(out.code, 1);
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(json["error"]["kind"], "not_found");
    assert!(json["error"]["msg"].as_str().unwrap().contains("0.702.0"));
}

#[test]
fn text_that_is_no_version_is_a_validation_error() {
    let out = print("latest", Format::Json);
    assert_eq!(out.code, 1);
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(json["error"]["kind"], "validation");
}
