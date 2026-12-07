//! The ticket commands in a terminal (NXS-331, cards B1–B4 of the approved design): `list` and
//! the lanes as aligned columns with a footer, `next` in its three groups, `show` as a page, and
//! the write commands as one `✓` line. Each test runs `nxs` with stdout a terminal and colour off
//! (`NO_COLOR`), so the expected text has no escape codes; JSON and Markdown are not touched.

mod common;

use std::ffi::OsString;
use std::fs;
use std::path::PathBuf;

use common::{json, nxs, nxs_on, scratch, stderr, stdout};
use nxs_v2::Terminal;
use serde_json::Value;

/// A terminal `width` columns wide, with colour off.
fn terminal(width: usize) -> Terminal {
    Terminal::new(true, Some(width), |name| {
        (name == "NO_COLOR").then(|| OsString::from("1"))
    })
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

    /// `nxs <args>`, which must succeed, as JSON.
    fn ok(&self, args: &[&str]) -> Value {
        let out = nxs(&self.base, &self.base.join("repo"), args);
        assert_eq!(out.code, 0, "{args:?}: {}", stdout(&out));
        json(&out)
    }

    /// `nxs <args>` in a terminal `width` columns wide, which must succeed: its stdout.
    fn screen(&self, width: usize, args: &[&str]) -> String {
        let out = nxs_on(terminal(width), &self.base, &self.base.join("repo"), args);
        assert_eq!(out.code, 0, "{args:?}: {}", stderr(&out));
        stdout(&out)
    }

    /// Creates a ticket of `kind` titled `title` with `args` besides, and returns its key.
    fn create(&self, kind: &str, title: &str, args: &[&str]) -> String {
        let mut all = vec![
            "ticket",
            "create",
            "--type",
            kind,
            "--title",
            title,
            "--description",
            "Why it exists",
        ];
        all.extend_from_slice(args);
        self.ok(&all)["key"].as_str().unwrap().to_owned()
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

/// `text` padded with spaces to `width` columns.
fn pad(text: &str, width: usize) -> String {
    format!("{text:<width$}")
}

// B1: `list` and the lanes.

#[test]
fn list_prints_five_aligned_columns_and_a_footer_counting_by_status() {
    let repo = Repo::new("pretty-list");
    let a = repo.create("chore", "Remove the sync retry", &["--priority", "P2"]);
    repo.ok(&["ticket", "claim", &a, "--assignee", "account:someone"]);
    let b = repo.create("bug", "Drain the request body", &["--priority", "P1"]);
    let c = repo.create("question", "Which order?", &[]);

    let screen = repo.screen(100, &["ticket", "list"]);

    let k = a.len().max(3);
    let row = |key: &str, kind: &str, status: &str, pri: &str, title: &str| {
        format!(
            "{}  {}  {}  {}  {title}\n",
            pad(key, k),
            pad(kind, 8),
            pad(status, 13),
            pad(pri, 3)
        )
    };
    let expected = [
        row("KEY", "TYPE", "STATUS", "PRI", "TITLE"),
        row(&a, "chore", "● in progress", "P2", "Remove the sync retry"),
        row(&b, "bug", "○ open", "P1", "Drain the request body"),
        row(&c, "question", "○ open", "–", "Which order?"),
        "\n3 tickets · 1 in progress · 2 open\n".to_owned(),
    ]
    .concat();
    assert_eq!(screen, expected);
}

#[test]
fn a_long_title_is_cut_to_the_width() {
    let repo = Repo::new("pretty-list-cut");
    let key = repo.create(
        "feature",
        "Keep a WrongSpace refusal's code on the ticket it names",
        &["--priority", "P2"],
    );

    let screen = repo.screen(60, &["ticket", "list"]);

    let line = screen.lines().nth(1).unwrap();
    assert_eq!(line.chars().count(), 60, "{screen}");
    assert!(line.starts_with(&key), "{screen}");
    assert!(line.ends_with('…'), "{screen}");
}

#[test]
fn verbose_adds_assignee_labels_and_due() {
    let repo = Repo::new("pretty-list-verbose");
    let key = repo.create(
        "feature",
        "Show a ticket",
        &[
            "--priority",
            "P2",
            "--label",
            "cli",
            "--label",
            "ux",
            "--due",
            "2026-12-24",
        ],
    );
    repo.ok(&["ticket", "claim", &key, "--assignee", "account:someone"]);

    let plain = repo.screen(120, &["ticket", "list"]);
    let verbose = repo.screen(120, &["-v", "ticket", "list"]);

    assert!(!plain.contains("ASSIGNEE"), "{plain}");
    let header = verbose.lines().next().unwrap();
    assert!(
        header.contains("PRI  ASSIGNEE") && header.ends_with("LABELS   DUE         TITLE"),
        "{verbose}"
    );
    let row = verbose.lines().nth(1).unwrap();
    assert!(
        row.contains("P2   someone   cli, ux  2026-12-24  Show a ticket"),
        "{verbose}"
    );
}

#[test]
fn the_lanes_and_search_print_as_list_does() {
    let repo = Repo::new("pretty-lanes");
    let key = repo.create("feature", "Find me", &["--priority", "P2"]);

    let list = repo.screen(100, &["ticket", "list"]);

    assert!(list.ends_with("\n1 ticket · 1 open\n"), "{list}");
    assert_eq!(repo.screen(100, &["ticket", "ready"]), list);
    assert_eq!(repo.screen(100, &["ticket", "search", "find"]), list);
    assert!(list.contains(&key));
}

#[test]
fn an_empty_list_says_so() {
    let repo = Repo::new("pretty-list-empty");

    assert_eq!(repo.screen(100, &["ticket", "closed"]), "0 tickets\n");
}

#[test]
fn a_page_counts_what_it_shows_of_the_total_and_names_the_next_token() {
    let repo = Repo::new("pretty-list-page");
    repo.create("feature", "One", &[]);
    repo.create("feature", "Two", &[]);

    let page = repo.screen(100, &["ticket", "list", "--limit", "1", "--paginate"]);
    let token = repo.ok(&["ticket", "list", "--limit", "1", "--paginate"])["next_token"]
        .as_str()
        .unwrap()
        .to_owned();

    assert!(
        page.ends_with(&format!(
            "\n1 of 2 tickets · 1 open\nnext page: --token {token}\n"
        )),
        "{page}"
    );
}

#[test]
fn list_json_and_markdown_stay_as_they_were() {
    let repo = Repo::new("pretty-list-formats");
    repo.create("feature", "One", &[]);
    let (base, dir) = (&repo.base, repo.base.join("repo"));

    let json = nxs_on(terminal(100), base, &dir, &["ticket", "list", "--json"]);
    let md = nxs_on(terminal(100), base, &dir, &["ticket", "list", "--md"]);

    assert_eq!(json, nxs(base, &dir, &["ticket", "list"]));
    assert_eq!(md, nxs(base, &dir, &["ticket", "list", "--md"]));
}

// B2: `next`.

#[test]
fn next_shows_its_three_tiers_under_headings_with_the_holder_at_the_right_and_a_hint() {
    let repo = Repo::new("pretty-next");
    let leaf = repo.create("feature", "Claimed leaf", &["--priority", "P2"]);
    repo.ok(&["ticket", "claim", &leaf, "--assignee", "account:someone"]);
    let epic = repo.create("epic", "Started epic", &["--priority", "P3"]);
    repo.ok(&["ticket", "claim", &epic, "--assignee", "account:someone"]);
    let child = repo.create("bug", "Its child", &["--parent", &epic]);
    let open = repo.create("chore", "Open", &["--priority", "P0"]);

    let screen = repo.screen(60, &["ticket", "next"]);

    let child_key = format!("  └ {child}");
    let k = child_key.chars().count();
    let room = 60 - (2 + k + 2 + 7 + 2 + 2 + 2) - 2 - "someone".len();
    let row = |key: &str, kind: &str, pri: &str, title: &str, holder: Option<&str>| {
        let start = format!("  {}  {}  {}  ", pad(key, k), pad(kind, 7), pad(pri, 2));
        match holder {
            Some(holder) => format!("{start}{}  {holder}\n", pad(title, room)),
            None => format!("{start}{title}\n"),
        }
    };
    let expected = [
        "In progress — claimed, can close\n".to_owned(),
        row(&leaf, "feature", "P2", "Claimed leaf", Some("someone")),
        "\nStarted epics\n".to_owned(),
        row(&epic, "epic", "P3", "Started epic", Some("someone")),
        row(&child_key, "bug", "–", "Its child", None),
        "\nReady\n".to_owned(),
        row(&open, "chore", "P0", "Open", None),
        format!("\ntake one: nxs ticket claim {open}\n"),
    ]
    .concat();
    assert_eq!(screen, expected);
}

#[test]
fn next_leaves_out_an_empty_tier_and_the_hint_without_a_ready_ticket() {
    let repo = Repo::new("pretty-next-claimed");
    let leaf = repo.create("feature", "Claimed leaf", &["--priority", "P2"]);
    repo.ok(&["ticket", "claim", &leaf, "--assignee", "account:someone"]);

    let screen = repo.screen(60, &["ticket", "next"]);

    assert!(
        screen.starts_with("In progress — claimed, can close\n"),
        "{screen}"
    );
    assert!(!screen.contains("Started epics"), "{screen}");
    assert!(!screen.contains("Ready"), "{screen}");
    assert!(!screen.contains("take one"), "{screen}");
}

#[test]
fn next_with_nothing_to_take_up_says_so() {
    let repo = Repo::new("pretty-next-empty");

    assert_eq!(repo.screen(60, &["ticket", "next"]), "nothing to take up\n");
}

#[test]
fn next_json_and_markdown_stay_as_they_were() {
    let repo = Repo::new("pretty-next-formats");
    repo.create("feature", "One", &[]);
    let (base, dir) = (&repo.base, repo.base.join("repo"));

    let json = nxs_on(terminal(100), base, &dir, &["ticket", "next", "--json"]);
    let md = nxs_on(terminal(100), base, &dir, &["ticket", "next", "--md"]);

    assert_eq!(json, nxs(base, &dir, &["ticket", "next"]));
    assert_eq!(md, nxs(base, &dir, &["ticket", "next", "--md"]));
}

// B3: `show`.

/// A closed dependency, an epic, and a claimed ticket under it with labels, texts, a note and a
/// PR: the ticket's key, the dependency's, the epic's, and the note's author, whose account
/// fingerprint the screen cuts to its first eight characters.
fn shown_ticket(repo: &Repo) -> (String, String, String, String) {
    let dep = repo.create("bug", "Retry once after a reset", &["--priority", "P1"]);
    repo.ok(&[
        "ticket",
        "work",
        &dep,
        "--pr",
        "https://github.com/o/r/pull/1",
        "--state",
        "merged",
    ]);
    repo.ok(&["ticket", "close", &dep, "--reason", "Done"]);
    let epic = repo.create("epic", "Sync hardening", &[]);
    let key = repo.create(
        "bug",
        "Drain the request body",
        &[
            "--priority",
            "P1",
            "--parent",
            &epic,
            "--label",
            "sync",
            "--label",
            "tests",
            "--depends-on",
            &dep,
            "--design",
            "Read first.",
            "--dod",
            "The gate reads the body.",
        ],
    );
    repo.ok(&["ticket", "claim", &key, "--assignee", "account:coder"]);
    let note = repo.ok(&["ticket", "note", &key, "Accept the rare error"]);
    repo.ok(&[
        "ticket",
        "work",
        &key,
        "--pr",
        "https://github.com/o/r/pull/355",
    ]);
    let author = note["created_by"].as_str().unwrap()[..8].to_owned();
    (key, dep, epic, author)
}

#[test]
fn show_prints_a_header_the_fields_the_texts_the_relations_and_the_notes() {
    let repo = Repo::new("pretty-show");
    let (key, dep, epic, author) = shown_ticket(&repo);

    let screen = repo.screen(60, &["ticket", "show", &key]);

    let k = epic.len().max("just now".len());
    let expected = [
        format!("{key}  bug · P1 · ● in progress · held by coder\n"),
        "Drain the request body\n\n".to_owned(),
        format!(
            "{}  {}  {}  sync, tests\n",
            pad("  Parent", 9),
            pad(&epic, k),
            pad("Labels", 7)
        ),
        format!(
            "{}  {}  {}  just now\n",
            pad("  Created", 9),
            pad("just now", k),
            pad("Updated", 7)
        ),
        "\nDescription\n  Why it exists\n".to_owned(),
        "\nDesign\n  Read first.\n".to_owned(),
        "\nDone when\n  The gate reads the body.\n".to_owned(),
        format!("\nDepends on  {dep}  ✓ done\n"),
        "Work        PR #355  open\n".to_owned(),
        format!("\nNotes\n  just now  {author}  Accept the rare error\n"),
    ]
    .concat();
    assert_eq!(screen, expected);
}

#[test]
fn show_wraps_a_text_to_the_width_and_indents_it() {
    let repo = Repo::new("pretty-show-wrap");
    let text = "The snapshot-bearer gate answers 401 before the body arrives, \
                so the client sees a reset instead of the refusal";
    let key = repo.create("bug", "Wrap", &["--design", text]);

    let screen = repo.screen(40, &["ticket", "show", &key]);

    let design: Vec<&str> = screen
        .lines()
        .skip_while(|l| *l != "Design")
        .skip(1)
        .take_while(|l| l.starts_with("  "))
        .collect();
    assert!(design.len() > 1, "{screen}");
    assert!(design.iter().all(|l| l.chars().count() <= 40), "{screen}");
    let words: Vec<&str> = design.iter().flat_map(|l| l.split_whitespace()).collect();
    assert_eq!(words.join(" "), text);
}

#[test]
fn show_leaves_the_object_id_to_verbose() {
    let repo = Repo::new("pretty-show-verbose");
    let created = repo.ok(&[
        "ticket",
        "create",
        "--type",
        "chore",
        "--title",
        "Plain",
        "--description",
        "Why",
    ]);
    let (key, id) = (
        created["key"].as_str().unwrap(),
        created["id"].as_str().unwrap(),
    );

    let plain = repo.screen(100, &["ticket", "show", key]);
    let verbose = repo.screen(100, &["-v", "ticket", "show", key]);

    assert!(
        plain.starts_with(&format!("{key}  chore · ○ open\nPlain\n")),
        "{plain}"
    );
    assert!(!plain.contains(id), "{plain}");
    assert!(
        verbose.lines().any(|l| l.contains("Id") && l.contains(id)),
        "{verbose}"
    );
}

#[test]
fn show_json_and_markdown_stay_as_they_were() {
    let repo = Repo::new("pretty-show-formats");
    let key = repo.create("feature", "One", &[]);
    let (base, dir) = (&repo.base, repo.base.join("repo"));

    let json = nxs_on(
        terminal(100),
        base,
        &dir,
        &["ticket", "show", &key, "--json"],
    );
    let md = nxs_on(terminal(100), base, &dir, &["ticket", "show", &key, "--md"]);

    assert_eq!(json, nxs(base, &dir, &["ticket", "show", &key]));
    assert_eq!(md, nxs(base, &dir, &["ticket", "show", &key, "--md"]));
}

// B4: the write commands.

impl Repo {
    /// `nxs ticket create` in a terminal: its stdout.
    fn create_on_screen(&self, kind: &str, title: &str, args: &[&str]) -> String {
        let mut all = vec![
            "ticket",
            "create",
            "--type",
            kind,
            "--title",
            title,
            "--description",
            "Why it exists",
        ];
        all.extend_from_slice(args);
        self.screen(100, &all)
    }
}

#[test]
fn create_prints_one_line_and_the_branch_below_it() {
    let repo = Repo::new("pretty-create");

    let screen = repo.create_on_screen(
        "feature",
        "Let a member see its role",
        &["--priority", "P1"],
    );

    let key = repo.ok(&["ticket", "list"])[0]["key"]
        .as_str()
        .unwrap()
        .to_owned();
    let branch = repo.ok(&["ticket", "branch", &key])["branch"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(
        screen,
        format!("✓ Created {key}  feature · P1  Let a member see its role\n  branch  {branch}\n")
    );
}

#[test]
fn create_quiet_prints_the_key_alone() {
    let repo = Repo::new("pretty-create-quiet");

    let screen = repo.create_on_screen("chore", "Quiet", &["-q"]);

    let key = repo.ok(&["ticket", "list"])[0]["key"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(screen, format!("{key}\n"));
}

#[test]
fn the_lifecycle_verbs_print_one_line_each() {
    let repo = Repo::new("pretty-lifecycle");
    let key = repo.create("feature", "Lifecycle", &[]);

    let claimed = repo.screen(
        100,
        &["ticket", "claim", &key, "--assignee", "account:carsten"],
    );
    let worked = repo.screen(
        100,
        &[
            "ticket",
            "work",
            &key,
            "--pr",
            "https://github.com/o/r/pull/355",
        ],
    );
    let closed = repo.screen(100, &["ticket", "close", &key, "--reason", "Shipped"]);
    let reopened = repo.screen(100, &["ticket", "reopen", &key, "--reason", "Again"]);
    let updated = repo.screen(100, &["ticket", "update", &key, "--set", "title=Renamed"]);

    assert_eq!(
        claimed,
        format!("✓ Claimed {key} — in progress, held by carsten\n")
    );
    assert_eq!(worked, format!("✓ Linked PR #355 to {key}\n"));
    assert_eq!(closed, format!("✓ Closed {key} as done — work: PR #355\n"));
    assert_eq!(reopened, format!("✓ Reopened {key} — open\n"));
    assert_eq!(updated, format!("✓ Updated {key}  Renamed\n"));
}

#[test]
fn close_as_replaced_names_the_ticket_that_carries_on() {
    let repo = Repo::new("pretty-close-replaced");
    let old = repo.create("feature", "Old", &[]);
    let new = repo.create("feature", "New", &[]);

    let closed = repo.screen(
        100,
        &[
            "ticket",
            "close",
            &old,
            "--reason",
            "Moved",
            "--as",
            "replaced",
            "--replaced-by",
            &new,
        ],
    );

    assert_eq!(
        closed,
        format!("✓ Closed {old} as replaced — replaced by {new}\n")
    );
}

#[test]
fn note_ref_and_branch_print_one_line() {
    let repo = Repo::new("pretty-note");
    let key = repo.create("feature", "Noted", &[]);
    let far = repo.ok(&[
        "ticket",
        "create",
        "--type",
        "chore",
        "--title",
        "Far",
        "--description",
        "Why",
    ]);
    let space = fs::read_to_string(repo.base.join("repo/nexus-flow.toml")).unwrap();
    let space = space
        .lines()
        .find(|l| l.trim_start().starts_with("repository"))
        .and_then(|l| l.split('"').nth(1))
        .unwrap()
        .to_owned();
    let target = format!(
        "{}/{}",
        space.chars().rev().collect::<String>(),
        far["id"].as_str().unwrap()
    );

    let noted = repo.screen(100, &["ticket", "note", &key, "A note"]);
    let cited = repo.screen(
        100,
        &[
            "ticket", "ref", &key, "--cites", &target, "--label", "far ka.1",
        ],
    );
    let uncited = repo.screen(
        100,
        &["ticket", "ref", &key, "--cites", &target, "--remove"],
    );
    let branch = repo.screen(100, &["ticket", "branch", &key]);

    assert_eq!(noted, format!("✓ Added a note to {key}\n"));
    assert_eq!(cited, format!("✓ {key} cites far ka.1\n"));
    assert_eq!(uncited, format!("✓ {key} no longer cites {target}\n"));
    let name = repo.ok(&["ticket", "branch", &key])["branch"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(branch, format!("{name}\n"));
}

#[test]
fn archive_and_unarchive_count_the_tickets() {
    let repo = Repo::new("pretty-archive");
    let key = repo.create("feature", "Archived", &[]);
    repo.ok(&[
        "ticket", "close", &key, "--reason", "No", "--as", "canceled",
    ]);
    let open = repo.create("feature", "Still open", &[]);

    let archived = repo.screen(100, &["ticket", "archive", &key]);
    let unarchived = repo.screen(100, &["ticket", "unarchive", &key]);
    let refused = repo.screen(100, &["ticket", "archive", &open]);

    assert_eq!(archived, "✓ Archived 1 ticket\n");
    assert_eq!(unarchived, "✓ Unarchived 1 ticket\n");
    let reason = repo.ok(&["ticket", "archive", &open])["results"][0]["reason"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(
        refused,
        format!("nothing archived\n  not archived {open}: {reason}\n")
    );
}

#[test]
fn the_write_commands_json_stays_as_it_was() {
    let repo = Repo::new("pretty-write-formats");
    let (base, dir) = (&repo.base, repo.base.join("repo"));
    let key = repo.create("feature", "One", &[]);

    // Each write's output is compared with a `show` taken right after it, before the next write,
    // so a later write's `updated_at` never falls between the two.
    let json = nxs_on(
        terminal(100),
        base,
        &dir,
        &["ticket", "claim", &key, "--json"],
    );
    let shown = nxs(base, &dir, &["ticket", "show", &key]);
    let updated_md = nxs_on(
        terminal(100),
        base,
        &dir,
        &["ticket", "update", &key, "--set", "title=One", "--md"],
    );
    let md = nxs_on(terminal(100), base, &dir, &["ticket", "show", &key, "--md"]);

    assert_eq!(json, shown);
    assert_eq!(updated_md, md);
}

// Colour: the `✓` line in green, the title bold and underlined, keys in lists in cyan.

#[test]
fn with_colour_the_write_line_is_green_the_title_underlined_and_keys_cyan() {
    let repo = Repo::new("pretty-colour");
    let key = repo.create("feature", "Coloured", &[]);
    let colour = Terminal::new(true, Some(100), |_| None);
    let (base, dir) = (&repo.base, repo.base.join("repo"));

    let claimed = stdout(&nxs_on(colour, base, &dir, &["ticket", "claim", &key]));
    let shown = stdout(&nxs_on(colour, base, &dir, &["ticket", "show", &key]));
    let listed = stdout(&nxs_on(colour, base, &dir, &["ticket", "list"]));

    assert!(claimed.starts_with("\x1b[32m✓ Claimed "), "{claimed:?}");
    assert!(shown.contains("\x1b[1;4mColoured\x1b[0m"), "{shown:?}");
    assert!(
        listed.contains(&format!("\x1b[36m{key}\x1b[0m")),
        "{listed:?}"
    );
}
