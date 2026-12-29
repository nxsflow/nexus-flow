//! NXS-651: `nxs needs-owner post | list | show | reply | done | reopen | close | priority | watch`,
//! `nxs repository set --ticket-link` and `nxs goal add | edit --target-date` (RFC 0014,
//! "Commands"). Each prints what its `Engine` counterpart returns, as JSON by default with the keys
//! in the order RFC 0014 lists them, and Markdown with `--md`; members as RFC 0013's `Person`. The
//! refusals print RFC 0014's codes, `board_transition_not_allowed` with the entry's `state`. The
//! watch's change lines are those of `Engine::board_watch`, which its own tests cover; here, the
//! line format of its snapshot.

mod common;

use std::fs;
use std::io::{self, Write};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::Duration;

use common::{json, options, scratch, stdout};
use nxs::{Outcome, Terminal};
use serde_json::Value;

/// The keys of an entry, in the order RFC 0014 lists them.
const ENTRY_KEYS: [&str; 30] = [
    "id",
    "key",
    "kind",
    "repository",
    "pr",
    "head",
    "first_head",
    "changed",
    "ticket",
    "ticket_priority",
    "url",
    "link",
    "entry_link",
    "summary",
    "goal",
    "priority",
    "state",
    "turn",
    "shown",
    "held",
    "code",
    "expedite",
    "waiting_since",
    "replies",
    "chat",
    "created_at",
    "created_by",
    "state_at",
    "state_by",
    "conflict",
];

/// A repository in a coordination space of its own, `app`, run by the device of `data/`.
struct Repo {
    base: PathBuf,
}

impl Repo {
    fn new(test: &str) -> Repo {
        let repo = Repo {
            base: scratch(test),
        };
        let out = repo.nxs(&["init"]);
        assert_eq!(out.code, 0, "{}", stdout(&out));
        let out = repo.nxs(&["space", "create-coordination", "--name", "app"]);
        assert_eq!(out.code, 0, "{}", stdout(&out));
        repo
    }

    fn dir(&self) -> PathBuf {
        self.base.join("repo")
    }

    fn nxs(&self, args: &[&str]) -> Outcome {
        let data = self.base.join("data");
        let argv = std::iter::once("nxs").chain(args.iter().copied());
        nxs::run(argv, &self.dir(), || Ok(options(&data)))
    }

    fn ok(&self, args: &[&str]) -> Value {
        let out = self.nxs(args);
        assert_eq!(out.code, 0, "{args:?}: {}", stdout(&out));
        json(&out)
    }

    fn error(&self, args: &[&str]) -> Value {
        let out = self.nxs(args);
        assert_eq!(out.code, 1, "{args:?}: {}", stdout(&out));
        json(&out)["error"].clone()
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

/// Whether `text` names `keys` as object keys in this order.
fn in_order(text: &str, keys: &[&str]) {
    let mut at = 0;
    for key in keys {
        let found = text[at..]
            .find(&format!("\"{key}\":"))
            .unwrap_or_else(|| panic!("{key} after byte {at} in {text}"));
        at += found + key.len();
    }
}

fn post(repo: &Repo, summary: &str) -> Value {
    repo.ok(&[
        "needs-owner",
        "post",
        "--ticket",
        "NXS-9",
        "--no-goal",
        "--summary",
        summary,
        "--priority",
        "P2",
    ])
}

#[test]
fn post_prints_the_entry_with_the_rfcs_keys_and_list_and_show_read_it() {
    let repo = Repo::new("needs-owner-post");
    let out = repo.nxs(&[
        "needs-owner",
        "post",
        "--ticket",
        "NXS-9",
        "--no-goal",
        "--summary",
        "Pick an option",
        "--priority",
        "P1",
    ]);
    assert_eq!(out.code, 0, "{}", stdout(&out));
    let text = stdout(&out);
    in_order(&text, &ENTRY_KEYS);
    in_order(&text, &["thread", "check"]);
    let posted = json(&out);
    assert_eq!(posted["kind"], "ticket");
    assert_eq!(posted["ticket"], "NXS-9");
    assert_eq!(posted["summary"], "Pick an option");
    assert_eq!(posted["priority"], 1);
    assert_eq!(posted["state"], "open");
    assert_eq!(posted["turn"], "owner");
    assert_eq!(posted["shown"], true);
    assert_eq!(posted["held"], Value::Null);
    assert_eq!(posted["head"], Value::Null);
    assert_eq!(posted["changed"], false);
    assert_eq!(posted["goal"], Value::Null);
    assert_eq!(posted["repository"]["name"], "app");
    assert_eq!(posted["repository"]["ticket_link"], Value::Null);
    assert_eq!(posted["created_by"]["kind"], "member");
    assert_eq!(posted["created_by"]["role"], "owner");
    assert_eq!(posted["thread"], serde_json::json!([]));
    assert_eq!(posted["check"], Value::Null);
    let key = posted["key"].as_str().unwrap().to_owned();

    let listed = repo.ok(&["needs-owner", "list"]);
    assert_eq!(listed.as_array().unwrap().len(), 1);
    assert_eq!(listed[0]["key"], key.as_str());
    assert!(listed[0].get("thread").is_none());
    let shown = repo.ok(&["needs-owner", "show", &key]);
    assert_eq!(shown["key"], key.as_str());
    let md = repo.nxs(&["needs-owner", "show", &key, "--md"]);
    assert_eq!(md.code, 0);
    assert!(stdout(&md).contains("Pick an option"), "{}", stdout(&md));
    let md = repo.nxs(&["needs-owner", "list", "--md"]);
    assert!(stdout(&md).contains(&key), "{}", stdout(&md));
}

#[test]
fn reply_done_reopen_close_and_priority_change_the_entry_and_its_thread() {
    let repo = Repo::new("needs-owner-thread");
    let key = post(&repo, "Decide")["key"].as_str().unwrap().to_owned();

    let out = repo.nxs(&["needs-owner", "reply", &key, "--body", "Which one?"]);
    assert_eq!(out.code, 0, "{}", stdout(&out));
    let thread_at = stdout(&out).find("\"thread\":").unwrap();
    in_order(
        &stdout(&out)[thread_at..],
        &["id", "kind", "body", "side", "author", "at"],
    );
    let replied = json(&out);
    assert_eq!(replied["turn"], "pm");
    assert_eq!(replied["shown"], false);
    let item = &replied["thread"][0];
    assert_eq!(item["kind"], "reply");
    assert_eq!(item["side"], "person");
    assert_eq!(item["author"]["role"], "owner");
    assert!(repo
        .ok(&["needs-owner", "list"])
        .as_array()
        .unwrap()
        .is_empty());
    assert_eq!(
        repo.ok(&["needs-owner", "list", "--mine"])
            .as_array()
            .unwrap()
            .len(),
        1
    );

    let moved = repo.ok(&[
        "needs-owner",
        "priority",
        &key,
        "P0",
        "--reason",
        "Blocks G2",
    ]);
    assert_eq!(moved["priority"], 0);
    assert_eq!(moved["thread"][1]["body"], "P0: Blocks G2");
    let done = repo.ok(&["needs-owner", "done", &key, "--comment", "Answered"]);
    assert_eq!(done["state"], "done");
    assert_eq!(done["turn"], Value::Null);
    assert_eq!(done["state_by"]["role"], "owner");
    let reopened = repo.ok(&["needs-owner", "reopen", &key, "--reason", "Not yet"]);
    assert_eq!(reopened["state"], "open");
    let closed = repo.ok(&["needs-owner", "close", &key, "--reason", "Moot"]);
    assert_eq!(closed["state"], "closed");
    assert_eq!(
        repo.ok(&["needs-owner", "list", "--all"])
            .as_array()
            .unwrap()
            .len(),
        1
    );

    let refused = repo.error(&["needs-owner", "done", &key]);
    assert_eq!(refused["kind"], "board_transition_not_allowed");
    assert_eq!(refused["state"], "closed");
    let missing = repo.error(&["needs-owner", "show", "zz.999"]);
    assert_eq!(missing["kind"], "not_found");
}

#[test]
fn a_post_refuses_what_rfc_0014_refuses() {
    let repo = Repo::new("needs-owner-refusals");
    let no_goal = repo.error(&[
        "needs-owner",
        "post",
        "--ticket",
        "NXS-9",
        "--summary",
        "Which goal?",
        "--priority",
        "P2",
    ]);
    assert_eq!(no_goal["kind"], "goal_required");
    let no_kind = repo.error(&[
        "needs-owner",
        "post",
        "--summary",
        "What?",
        "--no-goal",
        "--priority",
        "P2",
    ]);
    assert_eq!(no_kind["kind"], "validation");
    let priority = repo.error(&[
        "needs-owner",
        "post",
        "--url",
        "https://example.com/a",
        "--summary",
        "Read this",
        "--no-goal",
        "--priority",
        "P7",
    ]);
    assert_eq!(priority["kind"], "validation");
}

#[test]
fn the_ticket_link_is_set_checked_and_used_for_an_unresolved_ticket() {
    let repo = Repo::new("needs-owner-ticket-link");
    let out = repo.nxs(&[
        "repository",
        "set",
        "--ticket-link",
        "https://linear.app/nxs/issue/{ticket}",
    ]);
    assert_eq!(out.code, 0, "{}", stdout(&out));
    in_order(&stdout(&out), &["name", "space", "left", "ticket_link"]);
    let set = json(&out);
    assert_eq!(set["ticket_link"], "https://linear.app/nxs/issue/{ticket}");
    let listed = repo.ok(&["repository", "list"]);
    assert_eq!(
        listed[0]["ticket_link"],
        "https://linear.app/nxs/issue/{ticket}"
    );
    let invalid = repo.error(&["repository", "set", "--ticket-link", "http://x/{ticket}"]);
    assert_eq!(invalid["kind"], "ticket_link_invalid");

    let posted = post(&repo, "Answer it");
    assert_eq!(posted["link"], "https://linear.app/nxs/issue/NXS-9");

    let cleared = repo.ok(&["repository", "set", "--ticket-link", ""]);
    assert_eq!(cleared["ticket_link"], Value::Null);
}

#[test]
fn a_goal_takes_a_target_date_on_add_and_edit() {
    let repo = Repo::new("needs-owner-target-date");
    let added = repo.ok(&[
        "goal",
        "add",
        "--title",
        "Ship the board",
        "--target-date",
        "2027-01-03",
    ]);
    assert_eq!(added["target_date"], "2027-01-03");
    let key = added["key"].as_str().unwrap().to_owned();
    let edited = repo.ok(&["goal", "edit", &key, "--target-date", "2027-01-10"]);
    assert_eq!(edited["target_date"], "2027-01-10");
    let shown = repo.ok(&["goal", "show", &key]);
    assert_eq!(shown["target_date"], "2027-01-10");
    let cleared = repo.ok(&["goal", "edit", &key, "--target-date", ""]);
    assert_eq!(cleared["target_date"], Value::Null);
    let invalid = repo.error(&["goal", "edit", &key, "--target-date", "2027-02-30"]);
    assert_eq!(invalid["kind"], "target_date_invalid");
}

/// The write end of the pipe the watch prints to: it hands on each whole line, and fails once the
/// read end is dropped, as a closed pipe does.
struct Pipe {
    sender: Sender<String>,
    closing: Receiver<()>,
    partial: Vec<u8>,
}

impl Write for Pipe {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if self.closing.try_recv() == Err(mpsc::TryRecvError::Disconnected) {
            return Err(io::ErrorKind::BrokenPipe.into());
        }
        self.partial.extend_from_slice(bytes);
        while let Some(end) = self.partial.iter().position(|b| *b == b'\n') {
            let line: Vec<u8> = self.partial.drain(..=end).collect();
            let _ = self.sender.send(String::from_utf8(line).expect("utf-8"));
        }
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn watch_prints_a_snapshot_line_per_open_entry_in_rfc_0009s_line_format() {
    let repo = Repo::new("needs-owner-watch");
    let first = post(&repo, "Waiting")["key"].as_str().unwrap().to_owned();
    let (sender, receiver) = mpsc::channel();
    let (closed, closing) = mpsc::channel::<()>();
    let data = repo.base.join("data");
    let dir = repo.dir();
    thread::spawn(move || {
        let mut pipe = Pipe {
            sender,
            closing,
            partial: Vec::new(),
        };
        nxs::run_to(
            Terminal::NONE,
            ["nxs", "needs-owner", "watch"],
            &dir,
            || Ok(options(&data)),
            &mut pipe,
        )
    });
    let next = || match receiver.recv_timeout(Duration::from_secs(30)) {
        Ok(line) => line,
        Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => {
            panic!("no line within the wait")
        }
    };

    let line = next();
    in_order(&line, &["change", "origin", "entry", "reply"]);
    let snapshot: Value = serde_json::from_str(&line).unwrap();
    drop(closed);

    assert_eq!(snapshot["change"], "snapshot");
    assert_eq!(snapshot["origin"], "local");
    assert_eq!(snapshot["entry"]["key"], first.as_str());
    assert_eq!(snapshot["reply"], Value::Null);
    assert_eq!(snapshot["entry"]["summary"], "Waiting");
}

/// NXS-651: the watch syncs while it runs, so pm needs no `nxs sync --watch` beside it, which would
/// take the owner's answer into the database where the watch does not see it (NXS-656).
#[test]
fn watch_help_says_the_watch_syncs_itself_and_needs_no_sync_watch_beside_it() {
    let repo = Repo::new("needs-owner-watch-help");

    let out = repo.nxs(&["needs-owner", "watch", "--help"]);

    assert_eq!(out.code, 0, "{}", stdout(&out));
    let help = stdout(&out)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        help.contains("syncs while it runs") && help.contains("nxs sync --watch"),
        "{help}"
    );
}
