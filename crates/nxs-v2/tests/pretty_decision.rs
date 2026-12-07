//! The pretty view of `nxs decision` and `nxs prime` (NXS-332, cards B5 and B6): in a terminal
//! the index is a list under "Decisions in force (n)", each decision's title wrapped in its column
//! with the handle `show` takes below it, the superseded ones in a group of their own, and a hint
//! at the end; one decision reads as a page; `add` prints one line. JSON and Markdown stay as
//! they are.

mod common;

use std::ffi::OsString;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

use common::{json, nxs, nxs_on, scratch, stderr, stdout};
use nxs_v2::{Outcome, Terminal};
use serde_json::Value;

/// A terminal `width` columns wide, with `NO_COLOR` set.
fn plain(width: usize) -> Terminal {
    Terminal::new(true, Some(width), |name| {
        (name == "NO_COLOR").then(|| OsString::from("1"))
    })
}

/// A terminal `width` columns wide, with colour.
fn coloured(width: usize) -> Terminal {
    Terminal::new(true, Some(width), |_| None)
}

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

    /// A repository whose checkout is a git repository on `main` with one commit.
    fn with_git(test: &str) -> Repo {
        let repo = Repo::new(test);
        repo.git(&["init", "-q", "-b", "main"]);
        repo.git(&["commit", "-q", "--allow-empty", "-m", "Start"]);
        repo
    }

    fn nxs(&self, args: &[&str]) -> Outcome {
        nxs(&self.base, &self.base.join("repo"), args)
    }

    fn on(&self, terminal: Terminal, args: &[&str]) -> Outcome {
        nxs_on(terminal, &self.base, &self.base.join("repo"), args)
    }

    /// `nxs decision add` with `args`, which must succeed; returns the decision as JSON.
    fn add(&self, args: &[&str]) -> Value {
        let mut argv = vec![
            "decision",
            "add",
            "--why",
            "Decisions and status notes point at tickets all the time",
            "--instead-of",
            "A space per module per repository",
            "--decided-by",
            "Carsten",
        ];
        argv.extend_from_slice(args);
        let out = self.nxs(&argv);
        assert_eq!(out.code, 0, "{}", stdout(&out));
        json(&out)
    }

    fn git(&self, args: &[&str]) {
        let out = Command::new("git")
            .arg("-C")
            .arg(self.base.join("repo"))
            .args(args)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_AUTHOR_NAME", "Test")
            .env("GIT_AUTHOR_EMAIL", "test@example.invalid")
            .env("GIT_COMMITTER_NAME", "Test")
            .env("GIT_COMMITTER_EMAIL", "test@example.invalid")
            .output()
            .unwrap();
        assert!(out.status.success(), "git {args:?}");
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

const SPACES: &[&str] = &[
    "--title",
    "One NoCentralDB space per repository holds its tickets, decisions and status notes",
    "--topic",
    "storage",
    "--topic",
    "nocentraldb",
    "--topic",
    "spaces",
    "--ticket",
    "NEX-15",
    "--date",
    "2026-11-15",
    "--slug",
    "one-space-per-repository",
];

const HANDLE: &str = "2026-11-15-NEX-15-one-space-per-repository";

/// Two decisions, the newer superseding the older and not yet on main; their handles, old first.
fn superseded(repo: &Repo) -> (String, String) {
    let old = repo.add(&[
        "--title",
        "The old rule",
        "--topic",
        "store",
        "--ticket",
        "NEX-1",
        "--date",
        "2026-11-20",
    ]);
    let old = old["handle"].as_str().unwrap().to_owned();
    let new = repo.add(&[
        "--title",
        "The new rule",
        "--topic",
        "store",
        "--ticket",
        "NEX-2",
        "--date",
        "2026-11-24",
        "--supersedes",
        &old,
        "--pr",
        "https://github.com/nxsflow/nexus-flow/pull/77",
    ]);
    (old, new["handle"].as_str().unwrap().to_owned())
}

#[test]
fn the_index_wraps_each_title_in_its_column_with_the_handle_below_and_a_hint_at_the_end() {
    let repo = Repo::new("pretty-decision-list");
    repo.add(SPACES);

    let out = repo.on(plain(80), &["decision", "list"]);

    assert_eq!(out.code, 0, "{}", stderr(&out));
    assert_eq!(
        stdout(&out),
        format!(
            "Decisions in force (1)\n\
             \n  2026-11-15  NEX-15  One NoCentralDB space per repository holds its tickets,\n\
             \x20                     decisions and status notes\n\
             \x20                     {HANDLE}\n\
             \nread one: nxs decision show <handle>\n"
        )
    );
}

#[test]
fn superseded_decisions_are_a_group_of_their_own_and_not_yet_on_main_is_a_note() {
    let repo = Repo::with_git("pretty-decision-superseded");
    let (old, new) = superseded(&repo);

    let out = repo.on(plain(100), &["decision", "list"]);

    assert_eq!(
        stdout(&out),
        format!(
            "Decisions in force (1)\n\
             \n  2026-11-24  NEX-2  The new rule\n\
             \x20                    {new}\n\
             \x20                    not yet on main\n\
             \nSuperseded (1)\n\
             \n  2026-11-20  NEX-1  The old rule\n\
             \x20                    {old}\n\
             \x20                    superseded by {new}\n\
             \nread one: nxs decision show <handle>\n"
        )
    );
}

#[test]
fn the_index_in_colour_dims_the_date_and_handle_and_dims_the_superseded_group() {
    let repo = Repo::with_git("pretty-decision-colour");
    let (old, new) = superseded(&repo);

    let text = stdout(&repo.on(coloured(100), &["decision", "list"]));

    assert!(
        text.contains("  \x1b[2m2026-11-24\x1b[0m  \x1b[36mNEX-2\x1b[0m  The new rule\n"),
        "{text}"
    );
    assert!(text.contains(&format!("\x1b[2m{new}\x1b[0m\n")), "{text}");
    assert!(
        text.contains("\x1b[2mSuperseded (1)\x1b[0m\n"),
        "the group's heading is dim: {text}"
    );
    assert!(
        text.contains(
            "  \x1b[2m2026-11-20\x1b[0m  \x1b[2mNEX-1\x1b[0m  \x1b[2mThe old rule\x1b[0m\n"
        ),
        "a superseded row is dim: {text}"
    );
    assert!(text.contains(&format!("\x1b[2m{old}\x1b[0m\n")), "{text}");
}

#[test]
fn a_handle_wider_than_its_column_is_cut() {
    let repo = Repo::new("pretty-decision-narrow");
    repo.add(SPACES);

    let text = stdout(&repo.on(plain(50), &["decision", "list"]));

    let lines: Vec<&str> = text.lines().collect();
    assert!(
        lines.contains(&"                      2026-11-15-NEX-15-one-space…"),
        "{text}"
    );
    assert!(lines.iter().all(|l| l.chars().count() <= 50), "{text}");
}

#[test]
fn verbose_adds_the_object_id_below_the_handle() {
    let repo = Repo::new("pretty-decision-verbose");
    let decision = repo.add(SPACES);
    let id = decision["id"].as_str().unwrap();

    let text = stdout(&repo.on(plain(80), &["-v", "decision", "list"]));

    assert!(
        text.contains(&format!(
            "                      {HANDLE}\n                      {id}\n"
        )),
        "{text}"
    );
}

#[test]
fn an_empty_index_prints_its_sentence() {
    let repo = Repo::new("pretty-decision-empty");

    let all = repo.on(plain(80), &["decision", "list"]);
    let filtered = repo.on(plain(80), &["decision", "list", "--current"]);

    assert_eq!(stdout(&all), "No decisions are recorded.\n");
    assert_eq!(stdout(&filtered), "No decision matches the filters.\n");
}

#[test]
fn prime_prints_the_decisions_in_force_as_the_index_does() {
    let repo = Repo::with_git("pretty-prime");
    superseded(&repo);

    let prime = repo.on(plain(100), &["prime"]);
    let current = repo.on(plain(100), &["decision", "list", "--current"]);

    assert_eq!(prime.code, 0, "{}", stderr(&prime));
    let after_usage = stdout(&prime)
        .split_once("\n\nDecisions in force (1)\n")
        .map(|(usage, _)| usage.len() + 2)
        .expect("the decisions after the usage part");
    assert!(
        stdout(&prime).starts_with("Using nxs\n"),
        "{}",
        stdout(&prime)
    );
    assert_eq!(&stdout(&prime)[after_usage..], stdout(&current));
}

#[test]
fn prime_without_a_decision_says_none_is_in_force() {
    let repo = Repo::new("pretty-prime-empty");

    let out = repo.on(plain(80), &["prime"]);

    assert!(
        stdout(&out).ends_with("\n\nDecisions in force (0)\n"),
        "{}",
        stdout(&out)
    );
}

#[test]
fn show_prints_the_decision_as_a_page() {
    let repo = Repo::new("pretty-decision-show");
    repo.add(SPACES);

    let out = repo.on(plain(80), &["decision", "show", HANDLE]);

    assert_eq!(out.code, 0, "{}", stderr(&out));
    assert_eq!(
        stdout(&out),
        "One NoCentralDB space per repository holds its tickets, decisions and status\n\
         notes\n\
         2026-11-15 · NEX-15 · decided by Carsten · in force\n\
         \nWhy\n\
         \x20 Decisions and status notes point at tickets all the time\n\
         \nInstead of\n\
         \x20 A space per module per repository\n\
         \n  Topics  nocentraldb · spaces · storage\n"
    );
}

#[test]
fn show_in_colour_has_a_bold_underlined_title_and_in_force_in_green() {
    let repo = Repo::new("pretty-decision-show-colour");
    repo.add(&[
        "--title",
        "A short rule",
        "--topic",
        "store",
        "--ticket",
        "NEX-3",
        "--date",
        "2026-11-21",
    ]);

    let text = stdout(&repo.on(
        coloured(80),
        &["decision", "show", "2026-11-21-NEX-3-a-short-rule"],
    ));

    assert!(
        text.starts_with(
            "\x1b[1;4mA short rule\x1b[0m\n\
             \x1b[2m2026-11-21 · NEX-3 · decided by Carsten · \x1b[0m\x1b[32min force\x1b[0m\n"
        ),
        "{text}"
    );
    assert!(text.contains("\n\x1b[1mWhy\x1b[0m\n"), "{text}");
}

#[test]
fn show_wraps_the_body_and_names_the_superseded_and_superseding_handles() {
    let repo = Repo::with_git("pretty-decision-show-links");
    let (old, new) = superseded(&repo);
    let body = "The relay keeps every change it accepted, so a device that was away for a week \
                catches up from it.\n\n- a list item that is long enough to wrap onto a second \
                line of the page";
    let with_body = repo.add(&[
        "--title",
        "A rule with a body",
        "--topic",
        "store",
        "--ticket",
        "NEX-4",
        "--date",
        "2026-11-25",
        "--body",
        body,
    ]);
    let with_body = with_body["handle"].as_str().unwrap();

    let old_page = stdout(&repo.on(plain(60), &["decision", "show", &old]));
    let new_page = stdout(&repo.on(plain(60), &["decision", "show", &new]));
    let body_page = stdout(&repo.on(plain(60), &["decision", "show", with_body]));

    assert!(
        old_page.contains(&format!(
            "\n2026-11-20 · NEX-1 · decided by Carsten · superseded by {new}\n"
        )),
        "{old_page}"
    );
    assert!(
        old_page.ends_with(&format!("  Superseded by  {new}\n")),
        "{old_page}"
    );
    assert!(
        new_page
            .contains("\n2026-11-24 · NEX-2 · decided by Carsten · in force · not yet on main\n"),
        "{new_page}"
    );
    assert!(
        new_page.ends_with(&format!(
            "  Topics      store\n  Supersedes  {old}\n\
             \x20 PR          https://github.com/nxsflow/nexus-flow/pull/77\n"
        )),
        "{new_page}"
    );
    assert!(
        body_page.ends_with(
            "  Topics  store\n\
             \nThe relay keeps every change it accepted, so a device that\n\
             was away for a week catches up from it.\n\
             \n- a list item that is long enough to wrap onto a second line\n\
             \x20 of the page\n"
        ),
        "{body_page}"
    );
}

#[test]
fn verbose_show_adds_the_object_id_and_the_author() {
    let repo = Repo::new("pretty-decision-show-verbose");
    let decision = repo.add(SPACES);
    let (id, author) = (
        decision["id"].as_str().unwrap(),
        decision["author"].as_str().unwrap(),
    );

    let text = stdout(&repo.on(plain(100), &["-v", "decision", "show", HANDLE]));

    assert!(
        text.ends_with(&format!(
            "  Topics  nocentraldb · spaces · storage\n  Id      {id}\n  Author  {author}\n"
        )),
        "{text}"
    );
}

#[test]
fn list_full_prints_each_decision_as_show_does_separated_by_a_rule() {
    let repo = Repo::with_git("pretty-decision-full");
    let (old, new) = superseded(&repo);

    let full = stdout(&repo.on(plain(40), &["decision", "list", "--full"]));

    let old_page = stdout(&repo.on(plain(40), &["decision", "show", &old]));
    let new_page = stdout(&repo.on(plain(40), &["decision", "show", &new]));
    assert_eq!(
        full,
        format!("{old_page}\n{}\n\n{new_page}", "─".repeat(40))
    );
}

#[test]
fn add_prints_one_line_with_the_handle() {
    let repo = Repo::new("pretty-decision-add");
    let mut args = vec![
        "decision",
        "add",
        "--why",
        "w",
        "--instead-of",
        "i",
        "--decided-by",
        "Carsten",
    ];
    args.extend_from_slice(SPACES);

    let plain_out = repo.on(plain(80), &args);
    let coloured_out = repo.on(coloured(80), &args);

    assert_eq!(plain_out.code, 0, "{}", stderr(&plain_out));
    assert_eq!(stdout(&plain_out), format!("✓ Recorded {HANDLE}\n"));
    assert_eq!(
        stdout(&coloured_out),
        format!("\x1b[32m✓\x1b[0m Recorded {HANDLE}\n")
    );
    assert!(
        stderr(&coloured_out).starts_with("\x1b[33m! the handle "),
        "the warning stays: {}",
        stderr(&coloured_out)
    );
}
