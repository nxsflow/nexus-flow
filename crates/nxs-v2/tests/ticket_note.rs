//! `nxs ticket note <key> <text | -> [--reply-to <note id>]` (RFC 0002, "Notes"): adds an
//! append-only note to a ticket through `Engine::ticket_note` and prints it as `show` lists it;
//! `show` lists a ticket's notes oldest first. A reply names a note of the same ticket: one of
//! another ticket is `validation`, one the space does not hold `not_found`, and either writes
//! nothing. No command or flag changes a note once it is written.

mod common;

use std::fs;
use std::path::PathBuf;

use common::{json, nxs, options, scratch, stdout};
use serde_json::{json, Value};

struct Repo {
    base: PathBuf,
}

impl Repo {
    fn new(test: &str) -> Repo {
        let base = scratch(test);
        let out = nxs(&base, &base.join("repo"), &["init"]);
        assert_eq!(out.code, 0, "{}", stdout(&out));
        Repo { base }
    }

    fn nxs(&self, args: &[&str]) -> nxs_v2::Outcome {
        nxs(&self.base, &self.base.join("repo"), args)
    }

    /// Runs `nxs <args>` with `input` on stdin.
    fn nxs_stdin(&self, args: &[&str], input: &str) -> nxs_v2::Outcome {
        let data = self.base.join("data");
        let argv = std::iter::once("nxs").chain(args.iter().copied());
        nxs_v2::run_with_stdin(
            argv,
            &self.base.join("repo"),
            || Ok(options(&data)),
            &mut input.as_bytes(),
        )
    }

    /// Creates a chore titled `title` and returns its key.
    fn ticket(&self, title: &str) -> String {
        let out = self.nxs(&[
            "ticket",
            "create",
            "--type",
            "chore",
            "--title",
            title,
            "--description",
            "Why it exists",
            "-q",
        ]);
        assert_eq!(out.code, 0, "{}", stdout(&out));
        stdout(&out).trim().to_owned()
    }

    /// Adds a note to `key` with `args` after the key, and returns the note's JSON.
    fn note(&self, key: &str, args: &[&str]) -> Value {
        let mut all = vec!["ticket", "note", key];
        all.extend_from_slice(args);
        let out = self.nxs(&all);
        assert_eq!(out.code, 0, "{}", stdout(&out));
        json(&out)
    }

    fn show(&self, key: &str) -> Value {
        let out = self.nxs(&["ticket", "show", key]);
        assert_eq!(out.code, 0, "{}", stdout(&out));
        json(&out)
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

fn kind(out: &nxs_v2::Outcome) -> String {
    json(out)["error"]["kind"].as_str().unwrap().to_owned()
}

#[test]
fn note_prints_the_note_and_show_lists_the_notes_oldest_first() {
    let repo = Repo::new("ticket-note-order");
    let key = repo.ticket("A question");
    let other = repo.ticket("Another ticket");

    let first = repo.note(&key, &["Which option?"]);
    repo.note(&other, &["Elsewhere"]);
    let piped = repo.nxs_stdin(&["ticket", "note", &key, "-"], "Option a\n\nBecause.\n");
    assert_eq!(piped.code, 0, "{}", stdout(&piped));
    let second = json(&piped);
    let third = repo.note(
        &key,
        &["Restated", "--reply-to", second["id"].as_str().unwrap()],
    );

    let mut keys: Vec<&str> = first
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    assert_eq!(keys, ["body", "created_at", "created_by", "id", "reply_to"]);
    assert_eq!(first["body"], "Which option?");
    assert_eq!(first["reply_to"], Value::Null);
    assert_eq!(second["body"], "Option a\n\nBecause.\n");
    assert_eq!(third["reply_to"], second["id"]);
    assert_eq!(repo.show(&key)["notes"], json!([first, second, third]));
    assert_eq!(repo.show(&other)["notes"].as_array().unwrap().len(), 1);
}

#[test]
fn a_reply_to_a_note_of_another_ticket_or_to_no_note_is_refused_and_writes_nothing() {
    let repo = Repo::new("ticket-note-reply-refused");
    let key = repo.ticket("A question");
    let other = repo.ticket("Another ticket");
    let elsewhere = repo.note(&other, &["Elsewhere"]);
    let id = elsewhere["id"].as_str().unwrap();

    let other_ticket = repo.nxs(&["ticket", "note", &key, "An answer", "--reply-to", id]);
    let unknown = repo.nxs(&[
        "ticket",
        "note",
        &key,
        "An answer",
        "--reply-to",
        "0123456789abcdef0123456789abcdef",
    ]);
    let no_ticket = repo.nxs(&["ticket", "note", "zz.9", "An answer"]);

    assert_eq!(other_ticket.code, 1);
    assert_eq!(kind(&other_ticket), "validation");
    assert_eq!(kind(&unknown), "not_found");
    assert_eq!(kind(&no_ticket), "key_not_found");
    assert_eq!(repo.show(&key)["notes"], json!([]));
}

#[test]
fn show_md_lists_the_notes_under_their_own_heading() {
    let repo = Repo::new("ticket-note-md");
    let key = repo.ticket("A question");
    let note = repo.note(&key, &["Which option?"]);
    let id = note["id"].as_str().unwrap();
    let answer = repo.note(&key, &["Option a", "--reply-to", id]);

    let shown = repo.nxs(&["ticket", "show", &key, "--md"]);
    let printed = repo.nxs(&["ticket", "note", &key, "Restated", "--md"]);

    let expected = format!(
        "## Notes\n\n### {} · {}\n\n- Id: {id}\n\nWhich option?\n\n### {} · {}\n\n- Id: {}\n- Reply to: {id}\n\nOption a\n",
        note["created_at"].as_str().unwrap(),
        note["created_by"].as_str().unwrap(),
        answer["created_at"].as_str().unwrap(),
        answer["created_by"].as_str().unwrap(),
        answer["id"].as_str().unwrap(),
    );
    assert!(stdout(&shown).ends_with(&expected), "{}", stdout(&shown));
    let printed = stdout(&printed);
    assert!(printed.starts_with("### "), "{printed}");
    assert!(printed.ends_with("\n\nRestated\n"), "{printed}");
}

/// The verbs of a command or flag that would change or delete a note.
const CHANGES: &[&str] = &[
    "set", "update", "edit", "change", "rewrite", "amend", "redact", "delete", "remove", "restore",
    "undelete", "erase", "replace", "patch",
];

/// RFC 0002's verb that changes a ticket's fields and relations; it may stand beside `note` as
/// long as none of its flags names a note.
const TICKET_UPDATE: &str = "update";

/// The names listed under `heading` in a help text: the first word of each indented line.
fn listed(help: &str, heading: &str) -> Vec<String> {
    help.lines()
        .skip_while(|l| l.trim() != heading)
        .skip(1)
        .take_while(|l| l.starts_with(' '))
        .filter_map(|l| l.split_whitespace().next())
        .map(|w| w.trim_end_matches(',').to_owned())
        .collect()
}

#[test]
fn no_command_or_flag_changes_a_note() {
    let repo = Repo::new("ticket-note-append-only");
    let help = |args: &[&str]| {
        let out = repo.nxs(args);
        assert_eq!(out.code, 0, "{}", stdout(&out));
        stdout(&out)
    };

    let verbs = listed(&help(&["ticket", "--help"]), "Commands:");
    let mut flags = listed(&help(&["ticket", "note", "--help"]), "Options:");
    flags.sort();

    assert!(verbs.contains(&"note".to_owned()), "{verbs:?}");
    for verb in &verbs {
        if verb == TICKET_UPDATE {
            let options = listed(&help(&["ticket", verb, "--help"]), "Options:");
            let note = options.iter().any(|o| o.contains("note"));
            assert!(!note, "nxs ticket {verb} would change a note: {options:?}");
            continue;
        }
        let words: Vec<&str> = verb.split('-').collect();
        let changes = words.iter().any(|w| CHANGES.contains(w));
        assert!(!changes, "nxs ticket {verb} would change a note");
    }
    assert_eq!(flags, ["--json", "--md", "--reply-to", "-h", "-v"]);
}
