//! `nxs factory history` and `list` in a terminal (NXS-700): the member's short id, the local
//! time to the minute, a coloured diff without fences that keeps its `+` and `-`, and the first
//! version as one line with its size. `--md` and `--json` print the same bytes as before.

use nexus_flow_facade::{FactoryChange, FactoryHistory, FactoryPart};

use super::screen::{history, list};
use super::{History, List};
use crate::output::{Format, Style, Zone};

/// One hour east of UTC, so 09:15Z is told as 10:15.
const EAST: Zone = Zone::Fixed(3600);

const PM: &str = "a91f3c0e5b7d2946e8c1f0a3b5d7e9c2a4f6b8d0e2c4a6f8b0d2e4c6a8f0b202";
const PERSON: &str = "5e0c88b1d2f4a6c8e0b2d4f6a8c0e2b4d6f8a0c2e4b6d8f0a2c4e6b8d0f2a47c";

const V1: &str = "70abb1c607f745b7";
const V2: &str = "f61d5d971eb18eb2";
const V3: &str = "0c3e9b1a44d2f871";

fn style(color: bool) -> Style {
    Style {
        color,
        width: 100,
        verbose: false,
        now: 0,
    }
}

/// The first version of `config`, a shipped default of five lines.
fn first() -> FactoryChange {
    FactoryChange {
        previous: None,
        version: V1.to_owned(),
        diff: "@@ -0,0 +1,5 @@\n+# Config\n+\n+Base branch: main.\n+\n+Reviews: one.\n".to_owned(),
        why: "Installed the shipped default.".to_owned(),
        source: "shipped-default".to_owned(),
        by: PM.to_owned(),
        at: "2027-01-01T09:15:42.123456Z".to_owned(),
        proposal: None,
        ticket: None,
        gap: false,
    }
}

/// A person's edit of `config`.
fn edit() -> FactoryChange {
    FactoryChange {
        previous: Some(V1.to_owned()),
        version: V2.to_owned(),
        diff: "@@ -1,5 +1,5 @@\n # Config\n \n-Base branch: main.\n+Base branch: v2.\n \n Reviews: one.\n"
            .to_owned(),
        why: "The base branch is v2 now.".to_owned(),
        source: "person".to_owned(),
        by: PERSON.to_owned(),
        at: "2027-01-01T14:02:07.000981Z".to_owned(),
        proposal: None,
        ticket: Some("NXS-640".to_owned()),
        gap: false,
    }
}

/// A proposal pm made and a person accepted.
fn accepted() -> FactoryChange {
    FactoryChange {
        previous: Some(V2.to_owned()),
        version: V3.to_owned(),
        diff: "@@ -3,3 +3,3 @@\n Base branch: v2.\n \n-Reviews: one.\n+Reviews: two, one of them a person.\n"
            .to_owned(),
        why: "A second review catches what the first misses.\nThe merge gate counts both."
            .to_owned(),
        source: "person".to_owned(),
        by: PERSON.to_owned(),
        at: "2027-01-02T08:30:00.5Z".to_owned(),
        proposal: Some("FP-3".to_owned()),
        ticket: Some("NXS-700".to_owned()),
        gap: false,
    }
}

fn of(changes: Vec<FactoryChange>) -> History {
    let version = changes
        .first()
        .map_or(V1, |c| c.version.as_str())
        .to_owned();
    History::from(FactoryHistory {
        target: "config".to_owned(),
        version,
        unrecorded: false,
        changes,
    })
}

fn full() -> History {
    of(vec![accepted(), edit(), first()])
}

/// The golden file `name`, with `\e` for each escape character.
fn golden(name: &str) -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/golden")
        .join(name);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// `text` with each escape character written `\e`, as the golden files hold it.
fn visible(text: &str) -> String {
    text.replace('\x1b', "\\e")
}

#[test]
fn markdown_and_json_print_the_same_bytes_as_before() {
    let history = full();
    assert_eq!(
        Format::Md.render(&history),
        golden("factory-history.md"),
        "--md"
    );
    assert_eq!(
        Format::Json.render(&history),
        golden("factory-history.json"),
        "--json, and what a pipe gets"
    );
    let list = parts();
    assert_eq!(Format::Md.render(&list), golden("factory-list.md"), "--md");
    assert_eq!(
        Format::Json.render(&list),
        golden("factory-list.json"),
        "--json"
    );
}

#[test]
fn the_first_version_is_one_line_with_its_size() {
    let out = history(&of(vec![first()]), &style(true), EAST);
    assert_eq!(visible(&out), golden("factory-history-first.pretty"));
}

#[test]
fn an_edit_shows_its_diff_in_colour_without_fences() {
    let out = history(&of(vec![edit(), first()]), &style(true), EAST);
    assert_eq!(visible(&out), golden("factory-history-edit.pretty"));
}

#[test]
fn an_accepted_proposal_names_the_proposal_and_the_ticket() {
    let out = history(&full(), &style(true), EAST);
    assert_eq!(visible(&out), golden("factory-history-proposal.pretty"));
}

#[test]
fn without_colour_the_diff_keeps_its_plus_and_minus() {
    let out = history(&full(), &style(false), EAST);
    assert!(!out.contains('\x1b'), "{out}");
    assert_eq!(out, golden("factory-history-no-color.pretty"));
}

#[test]
fn the_screen_says_when_the_text_was_edited_without_a_record_or_after_a_gap() {
    let mut gapped = edit();
    gapped.gap = true;
    let mut record = of(vec![gapped, first()]);
    record.unrecorded = true;
    let out = history(&record, &style(false), EAST);
    assert!(
        out.contains("! Edited after the newest change, without a record."),
        "{out}"
    );
    assert!(
        out.contains("! After a gap: the version before is not the change before's."),
        "{out}"
    );
    let none = history(&of(vec![]), &style(false), EAST);
    assert!(none.contains("No change is recorded."), "{none}");
}

#[test]
fn control_characters_from_another_member_are_escaped() {
    let mut hostile = edit();
    hostile.why = "Fine.\x1b]0;owned\x07\x1b[2J".to_owned();
    hostile.diff = "@@ -1 +1 @@\n-a\n+b\x1b[31m\u{202e}\r\n".to_owned();
    hostile.ticket = Some("NXS-1\x1b[0m".to_owned());
    hostile.at = "soon\x1b[2J".to_owned();
    hostile.by = "\x1b[8mx".to_owned();
    let out = history(&of(vec![hostile]), &style(false), EAST);
    assert!(!out.contains('\x1b'), "{out:?}");
    assert!(!out.contains('\x07'), "{out:?}");
    assert!(!out.contains('\r'), "{out:?}");
    assert!(!out.contains('\u{202e}'), "{out:?}");
    assert!(
        out.contains("Fine.\\u{1b}]0;owned\\u{7}\\u{1b}[2J"),
        "{out}"
    );
}

fn parts() -> List {
    List {
        parts: vec![
            FactoryPart {
                target: "factory".to_owned(),
                version: "9a0b1c2d3e4f5061".to_owned(),
                changed_at: None,
                changed_by: None,
                open: None,
                retired: false,
                changed_why: None,
                changed_source: None,
                proposals: vec![],
            },
            FactoryPart {
                target: "config".to_owned(),
                version: V3.to_owned(),
                changed_at: Some("2027-01-02T08:30:00.5Z".to_owned()),
                changed_by: Some(PERSON.to_owned()),
                open: Some("FP-4".to_owned()),
                retired: false,
                changed_why: Some("A second review.".to_owned()),
                changed_source: Some("person".to_owned()),
                proposals: vec!["FP-4".to_owned()],
            },
        ]
        .into_iter()
        .map(super::Part::from)
        .collect(),
    }
}

#[test]
fn list_shows_local_times_and_short_member_ids() {
    let out = list(&parts(), &style(false), EAST);
    assert_eq!(out, golden("factory-list.pretty"));
}

#[test]
fn the_printed_screen_escapes_a_text_once_as_the_screen_does() {
    let mut hostile = edit();
    hostile.why = "Fine.\x1b]0;owned\x07\x1b[2J\u{202e}".to_owned();
    let record = of(vec![hostile, first()]);
    for color in [false, true] {
        let printed = Format::Pretty(style(color)).render(&record);
        assert_eq!(printed, history(&record, &style(color), Zone::Local));
        assert!(
            printed.contains("Fine.\\u{1b}]0;owned\\u{7}\\u{1b}[2J\\u{202e}"),
            "{printed}"
        );
    }
    let printed = Format::Pretty(style(true)).render(&full());
    assert_eq!(printed, history(&full(), &style(true), Zone::Local));
}

#[test]
fn a_reason_with_windows_line_endings_prints_its_lines_without_a_carriage_return() {
    let mut windows = edit();
    windows.why = "First line.\r\nSecond line.\r\n".to_owned();
    let out = Format::Pretty(style(false)).render(&of(vec![windows, first()]));
    assert!(out.contains("  First line.\n  Second line.\n"), "{out}");
    assert!(!out.contains('\r') && !out.contains("\\u{d}"), "{out}");
}
