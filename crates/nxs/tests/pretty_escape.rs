//! NXS-709: text from a space prints in a terminal with its control characters escaped. Each
//! screen below shows a text that holds an escape sequence, a bell, a carriage return and
//! bidirectional controls; none of them reaches the output as it is, while umlauts, emoji and
//! line breaks stay. `--md` and `--json` stay as they are.

mod common;

use std::ffi::OsString;
use std::fs;
use std::path::PathBuf;

use common::{json, nxs, nxs_on, scratch, stderr, stdout};
use nxs::Terminal;
use serde_json::json;

/// A text with an escape sequence that clears the screen, one that sets the window title, a
/// bell, a carriage return, a right-to-left override and an Arabic letter mark, between
/// ordinary words, umlauts and an emoji.
const HOSTILE: &str =
    "Fine \x1b[2J\x1b]0;owned\x07 then\rover \u{202e}txt\u{202c} \u{61c}mark Grüße 🙂";

/// [`HOSTILE`] without its carriage return, for a field that must be one line: the title of a
/// ticket, decision, goal or request, a board entry's summary, a note's headline.
const LINE: &str = "Fine \x1b[2J\x1b]0;owned\x07 then \u{202e}txt\u{202c} \u{61c}mark Grüße 🙂";

/// How the clearing sequence prints once escaped.
const ESCAPED: &str = "\\u{1b}[2J";

/// A terminal 400 columns wide, with `NO_COLOR` set, so nothing is cut.
fn plain() -> Terminal {
    Terminal::new(true, Some(400), |name| {
        (name == "NO_COLOR").then(|| OsString::from("1"))
    })
}

/// A terminal 400 columns wide, with colour.
fn coloured() -> Terminal {
    Terminal::new(true, Some(400), |_| None)
}

/// Asserts that `text`, printed for `what`, holds none of [`HOSTILE`]'s controls as they are,
/// and holds its escaped form and its ordinary characters.
fn escaped(what: &str, text: &str) {
    for raw in ['\x07', '\r', '\u{202e}', '\u{202c}', '\u{61c}'] {
        assert!(
            !text.contains(raw),
            "{what}: {raw:?} reached the terminal in {text:?}"
        );
    }
    assert!(
        !text.contains("\x1b[2J") && !text.contains("\x1b]"),
        "{what}: an escape sequence reached the terminal in {text:?}"
    );
    assert!(text.contains(ESCAPED), "{what}: {text}");
    assert!(text.contains("Grüße 🙂"), "{what}: {text}");
}

/// Two repositories in a coordination group, as the request screens need.
struct Group {
    base: PathBuf,
}

impl Group {
    fn new(test: &str) -> Group {
        let group = Group {
            base: scratch(test),
        };
        for folder in ["infra", "app"] {
            fs::create_dir_all(group.base.join(folder)).unwrap();
            let out = group.nxs(folder, &["init"]);
            assert_eq!(out.code, 0, "{}", stdout(&out));
        }
        let created = group.nxs(
            "infra",
            &["space", "create-coordination", "--name", "central-infra"],
        );
        let coordination = json(&created)["coordination"].as_str().unwrap().to_owned();
        let joined = group.nxs(
            "app",
            &["space", "join-coordination", &coordination, "--name", "app"],
        );
        assert_eq!(joined.code, 0, "{}", stdout(&joined));
        group
    }

    fn nxs(&self, folder: &str, args: &[&str]) -> nxs::Outcome {
        nxs(&self.base, &self.base.join(folder), args)
    }

    /// `nxs <args>` in `folder`, which must succeed: what it printed as JSON.
    fn ok(&self, folder: &str, args: &[&str]) -> serde_json::Value {
        let out = self.nxs(folder, args);
        assert_eq!(out.code, 0, "{args:?}: {}", stdout(&out));
        json(&out)
    }

    /// `nxs <args>` in `folder` on `terminal`, which must succeed: its stdout.
    fn on(&self, terminal: Terminal, folder: &str, args: &[&str]) -> String {
        let out = nxs_on(terminal, &self.base, &self.base.join(folder), args);
        assert_eq!(out.code, 0, "{args:?}: {}", stderr(&out));
        stdout(&out)
    }

    /// Asserts that `args` in `folder` prints [`HOSTILE`] escaped, with and without colour.
    fn screen(&self, folder: &str, args: &[&str]) {
        let what = args.join(" ");
        escaped(&what, &self.on(plain(), folder, args));
        escaped(&what, &self.on(coloured(), folder, args));
    }
}

impl Drop for Group {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

#[test]
fn ticket_screens_print_text_from_the_space_with_its_control_characters_escaped() {
    let group = Group::new("escape-ticket");
    let description = format!("First line.\n{HOSTILE}\nLast line.");
    let key = group.ok(
        "app",
        &[
            "ticket",
            "create",
            "--type",
            "chore",
            "--title",
            LINE,
            "--description",
            &description,
        ],
    )["key"]
        .as_str()
        .unwrap()
        .to_owned();
    group.ok("app", &["ticket", "note", &key, HOSTILE]);

    group.screen("app", &["ticket", "show", &key]);
    group.screen("app", &["ticket", "list"]);
    group.screen("app", &["ticket", "next"]);
    let shown = group.on(plain(), "app", &["ticket", "show", &key]);
    assert!(
        shown.contains("First line.\n") && shown.contains("Last line."),
        "line breaks stay: {shown}"
    );
}

#[test]
fn decision_screens_print_text_from_the_space_with_its_control_characters_escaped() {
    let group = Group::new("escape-decision");
    let added = group.ok(
        "app",
        &[
            "decision",
            "add",
            "--title",
            LINE,
            "--why",
            HOSTILE,
            "--instead-of",
            HOSTILE,
            "--topic",
            "escape",
            "--decided-by",
            LINE,
            "--date",
            "2027-01-02",
        ],
    );
    let id = added["id"].as_str().unwrap().to_owned();

    group.screen("app", &["decision", "list"]);
    group.screen("app", &["decision", "show", &id]);
}

#[test]
fn goal_screens_print_text_from_the_space_with_its_control_characters_escaped() {
    let group = Group::new("escape-goal");
    let goal = group.ok("app", &["goal", "add", "--title", LINE, "--focus"]);
    let key = goal["key"].as_str().unwrap().to_owned();

    group.screen("app", &["goal", "list"]);
    group.screen("app", &["goal", "show", &key]);
}

#[test]
fn request_screens_print_text_from_the_space_with_its_control_characters_escaped() {
    let group = Group::new("escape-request");
    let created = group.ok(
        "app",
        &[
            "request",
            "create",
            "--to",
            "central-infra",
            "--title",
            LINE,
            "--body",
            HOSTILE,
        ],
    );
    let key = created["key"].as_str().unwrap().to_owned();
    group.ok("app", &["request", "comment", &key, "--body", HOSTILE]);

    group.screen("app", &["request", "list"]);
    group.screen("app", &["request", "show", &key]);
}

#[test]
fn the_owners_board_prints_text_from_the_space_with_its_control_characters_escaped() {
    let group = Group::new("escape-board");
    let posted = group.ok(
        "app",
        &[
            "needs-owner",
            "post",
            "--ticket",
            "NXS-9",
            "--no-goal",
            "--summary",
            LINE,
            "--priority",
            "P2",
        ],
    );
    let key = posted["key"].as_str().unwrap().to_owned();

    group.screen("app", &["needs-owner", "list"]);
    group.screen("app", &["needs-owner", "show", &key]);
}

#[test]
fn status_notes_print_text_from_the_space_with_their_control_characters_escaped() {
    let group = Group::new("escape-status");
    let note = json!({
        "date": "2027-01-02",
        "time_zone": "Europe/Berlin",
        "since": "2027-01-02T00:00:00Z",
        "until": "2027-01-02T10:00:00Z",
        "headline": LINE,
        "body": HOSTILE,
        "items": [{ "kind": "changed", "text": LINE }],
    });
    fs::write(group.base.join("app/note.json"), note.to_string()).unwrap();
    group.ok("app", &["status", "write", "note.json"]);

    group.screen("app", &["status", "list"]);
    group.screen("app", &["status", "show"]);
}

#[test]
fn an_error_that_names_text_prints_it_with_its_control_characters_escaped() {
    let group = Group::new("escape-error");
    let key = format!("NXS-1{HOSTILE}");
    let out = nxs_on(
        plain(),
        &group.base,
        &group.base.join("app"),
        &["ticket", "show", &key],
    );
    assert_ne!(out.code, 0);
    let text = format!("{}{}", stdout(&out), stderr(&out));
    for raw in ['\x07', '\r', '\u{202e}', '\u{61c}', '\x1b'] {
        assert!(
            !text.contains(raw),
            "{raw:?} reached the terminal in {text:?}"
        );
    }
}

#[test]
fn md_and_json_keep_the_text_as_it_was_written() {
    let group = Group::new("escape-md-json");
    let key = group.ok(
        "app",
        &[
            "ticket",
            "create",
            "--type",
            "chore",
            "--title",
            LINE,
            "--description",
            "Why",
        ],
    )["key"]
        .as_str()
        .unwrap()
        .to_owned();
    let shown = group.ok("app", &["ticket", "show", &key]);
    assert_eq!(shown["title"], LINE, "JSON escapes the string itself");
    let md = group.nxs("app", &["ticket", "show", &key, "--md"]);
    assert!(
        stdout(&md).contains(LINE),
        "--md prints the text as written"
    );
}
